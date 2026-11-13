//! Reference implementation of the nebula (the shader mirrors it) and the lighting it gives.
//!
//! Integer hashing and a fixed octave count keep the result identical on every OS; the GPU
//! version differs only by float rounding. Stars are drawn by the shader alone: they are far too
//! small to matter for lighting.

use crate::world::WorldParams;

/// Hash of an integer lattice point, uniform over `u32`.
pub(crate) fn hash3(x: i32, y: i32, z: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343)
        ^ (y as u32).wrapping_mul(0xD816_3841)
        ^ (z as u32).wrapping_mul(0xCB1A_B31F);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub(crate) fn smoothstep(lo: f32, hi: f32, x: f32) -> f32 {
    smooth(((x - lo) / (hi - lo)).clamp(0.0, 1.0))
}

/// Smooth value noise in `[0, 1]`, trilinear between hashed lattice points.
pub fn value_noise(p: [f32; 3]) -> f32 {
    let f = p.map(f32::floor);
    let t = [p[0] - f[0], p[1] - f[1], p[2] - f[2]].map(smooth);
    let (x, y, z) = (f[0] as i32, f[1] as i32, f[2] as i32);
    let corner =
        |dx: i32, dy: i32, dz: i32| (hash3(x + dx, y + dy, z + dz) >> 8) as f32 / 16_777_215.0;
    let lerp_x = |dy: i32, dz: i32| mix(corner(0, dy, dz), corner(1, dy, dz), t[0]);
    let lerp_y = |dz: i32| mix(lerp_x(0, dz), lerp_x(1, dz), t[1]);
    mix(lerp_y(0), lerp_y(1), t[2])
}

/// Five octaves of [`value_noise`], normalised to `[0, 1]`.
pub(crate) fn fbm(p: [f32; 3]) -> f32 {
    let (mut sum, mut amp, mut freq, mut norm) = (0.0, 0.5, 1.0, 0.0);
    for _ in 0..5 {
        sum += amp * value_noise(p.map(|c| c * freq));
        norm += amp;
        amp *= 0.5;
        freq *= 2.03;
    }
    sum / norm
}

fn add(p: [f32; 3], q: [f32; 3]) -> [f32; 3] {
    [p[0] + q[0], p[1] + q[1], p[2] + q[2]]
}

/// Linear RGB of the nebula seen along the unit vector `dir` (black where there is none).
pub fn nebula_color(world: &WorldParams, dir: [f32; 3]) -> [f32; 3] {
    let offset = world.seed_offset();
    let p = add(dir.map(|c| c * world.nebula_scale), offset);
    // Domain warp: bends the clouds into filaments.
    let warp = [
        fbm(add(p, [31.7, 0.0, 0.0])),
        fbm(add(p, [0.0, 17.1, 0.0])),
        fbm(add(p, [0.0, 0.0, 43.3])),
    ];
    let q = [
        p[0] + (warp[0] - 0.5) * 1.5,
        p[1] + (warp[1] - 0.5) * 1.5,
        p[2] + (warp[2] - 0.5) * 1.5,
    ];
    let density = fbm(q);
    let cloud = smoothstep(0.38, 0.78, density);
    let core = smoothstep(0.62, 0.9, density);
    let t = fbm(add(q.map(|c| c * 0.5), [9.0; 3]));
    let [a, b, c] = world.palette;
    let colour = if t < 0.5 {
        [0, 1, 2].map(|i| mix(a[i], b[i], t * 2.0))
    } else {
        [0, 1, 2].map(|i| mix(b[i], c[i], (t - 0.5) * 2.0))
    };
    let strength = world.nebula_amount * (cloud * 0.6 + world.nebula_glow * core);
    colour.map(|v| v * strength)
}

/// How the sky lights the scene: two ambient colours (from below / from above) and one key light.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldLight {
    /// Ambient colour for surfaces facing down.
    pub ambient_down: [f32; 3],
    /// Ambient colour for surfaces facing up.
    pub ambient_up: [f32; 3],
    /// Unit vector towards the key light.
    pub key_dir: [f32; 3],
    /// Colour of the key light.
    pub key_color: [f32; 3],
}

/// Ambient levels and key light of an empty, nebula-less space.
const BASE_DOWN: [f32; 3] = [0.018, 0.021, 0.030];
const BASE_UP: [f32; 3] = [0.075, 0.088, 0.120];
const BASE_KEY_DIR: [f32; 3] = [0.55, 0.75, 0.20];
const BASE_KEY_COLOR: [f32; 3] = [1.0, 0.95, 0.88];
/// Number of directions sampled to find the light of the sky.
const SAMPLES: usize = 96;

fn normalized(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len < 1e-6 {
        BASE_KEY_DIR
    } else {
        v.map(|c| c / len)
    }
}

/// The light the sky casts, from a fixed set of sample directions (a Fibonacci spiral).
/// Ambient follows the mean nebula colour of each hemisphere; the key light leans towards the
/// brightest part of the nebula and takes its tint. With no nebula the classic look is kept.
pub fn lighting(world: &WorldParams) -> WorldLight {
    let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
    let (mut up, mut down) = ([0.0f32; 3], [0.0f32; 3]);
    let (mut dir_sum, mut colour_sum, mut weight_sum, mut lum_sum) =
        ([0.0f32; 3], [0.0f32; 3], 0.0, 0.0);
    for i in 0..SAMPLES {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / SAMPLES as f32;
        let r = (1.0 - y * y).max(0.0).sqrt();
        let a = golden * i as f32;
        let dir = [r * a.cos(), y, r * a.sin()];
        let c = nebula_color(world, dir);
        let lum = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let target = if y >= 0.0 { &mut up } else { &mut down };
        for k in 0..3 {
            target[k] += c[k];
            colour_sum[k] += c[k] * lum;
            dir_sum[k] += dir[k] * lum;
        }
        weight_sum += lum;
        lum_sum += lum;
    }
    let per_hemisphere = SAMPLES as f32 / 2.0;
    let gain = world.light_intensity;
    let ambient = |base: [f32; 3], sum: [f32; 3]| {
        [0, 1, 2].map(|k| (base[k] + 0.6 * sum[k] / per_hemisphere) * gain)
    };
    // How much the nebula takes over the key light: nothing when dark, at most 60 %.
    let lean = (lum_sum / SAMPLES as f32 * 8.0).clamp(0.0, 0.6);
    let (key_dir, key_tint) = if weight_sum > 1e-6 {
        let top = colour_sum.map(|c| c / weight_sum);
        let peak = top[0].max(top[1]).max(top[2]).max(1e-6);
        (
            normalized(dir_sum.map(|c| c / weight_sum)),
            top.map(|c| c / peak),
        )
    } else {
        (normalized(BASE_KEY_DIR), BASE_KEY_COLOR)
    };
    let base_dir = normalized(BASE_KEY_DIR);
    WorldLight {
        ambient_down: ambient(BASE_DOWN, down),
        ambient_up: ambient(BASE_UP, up),
        key_dir: normalized([0, 1, 2].map(|k| mix(base_dir[k], key_dir[k], lean))),
        key_color: [0, 1, 2].map(|k| mix(BASE_KEY_COLOR[k], key_tint[k], lean) * gain),
    }
}
