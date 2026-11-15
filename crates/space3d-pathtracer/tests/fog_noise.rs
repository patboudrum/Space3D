//! Patchy haze (a noise on the fog's density) against closed forms computed on the CPU with the
//! same noise: delta tracking for what the camera sees, ratio tracking for the shadow rays.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_pathtracer::{FogNoise, PtCamera, PtMaterial, PtObject, PtScene};
use space3d_spacekit::{FogParams, LightKind};

const W: u32 = 48;
const H: u32 = 36;

fn fog(color: [f32; 3], visibility: f32, height: f32) -> FogParams {
    FogParams {
        enabled: true,
        color,
        visibility,
        height,
        base: 0.0,
        glow: 0.0,
        sky: 1.0,
        rays: 0.0,
        noise: FogNoise::default(),
    }
}

fn clouds(amount: f32, scale: f32) -> FogNoise {
    FogNoise {
        amount,
        scale,
        octaves: 3,
        seed: 5,
    }
}

fn near(value: f32, expected: f32, tolerance: f32) -> bool {
    (value - expected).abs() <= tolerance * expected
}

/// World direction of the ray through the centre of pixel `(i, j)`.
fn pixel_dir(camera: &PtCamera, i: u32, j: u32) -> DVec3 {
    let tan = (camera.fov_y * 0.5).tan();
    let x = (f64::from(i) + 0.5) / f64::from(W) * 2.0 - 1.0;
    let y = 1.0 - (f64::from(j) + 0.5) / f64::from(H) * 2.0;
    let aspect = f64::from(W) / f64::from(H);
    (camera.forward + camera.right * (x * tan * aspect) + camera.up * (y * tan)).normalize()
}

/// Optical depth of the noisy fog along `o + t * d`, `t` in `0..length` (midpoint rule).
fn depth(fog: &FogParams, noise: &FogNoise, o: DVec3, d: DVec3, length: f64, steps: u32) -> f64 {
    let dt = length / f64::from(steps);
    (0..steps)
        .map(|i| {
            let at = o + d * ((f64::from(i) + 0.5) * dt);
            fog.density_at(at.y) * f64::from(noise.factor(at.to_array())) * dt
        })
        .sum()
}

fn glow(strength: f32) -> PtMaterial {
    PtMaterial {
        base_color: [0.0; 3],
        metallic: 0.0,
        roughness: 1.0,
        specular: 0.0,
        emission: [strength; 3],
        ..PtMaterial::DEFAULT
    }
}

#[test]
fn a_glowing_floor_is_dimmed_by_the_noisy_transmittance() {
    let Some(gpu) = device() else { return };
    // An absorbing fog (black albedo) with gaps: the camera's rays reach the floor with the
    // probability exp(-optical depth of the noisy density), per pixel (delta tracking).
    let fog = fog([0.0; 3], 20.0, 10.0);
    let noise = clouds(0.9, 5.0);
    let scene = PtScene {
        objects: vec![PtObject::new(plane(400.0), DMat4::IDENTITY, 1)],
        materials: vec![glow(1.0)],
        fog: FogParams { noise, ..fog },
        ..PtScene::default()
    };
    let eye = DVec3::new(0.0, 20.0, 0.0);
    let camera = PtCamera::look_at(eye, DVec3::ZERO, DVec3::NEG_Z, 40f64.to_radians());
    let image = render(&gpu, &scene, &camera, &options(W, H, 512));
    let (mut sum, mut plain, mut n) = (0.0, 0.0, 0.0);
    for j in 10..26 {
        for i in 16..32 {
            let d = pixel_dir(&camera, i, j);
            let length = -eye.y / d.y;
            sum += (-depth(&fog, &noise, eye, d, length, 400)).exp();
            plain += fog.transmittance(eye.y, d.y, length);
            n += 1.0;
        }
    }
    let (expected, plain) = ((sum / n) as f32, (plain / n) as f32);
    assert!(
        (expected - plain).abs() > 0.08 * plain,
        "the noise must matter: {expected} vs {plain}"
    );
    let m = mean(&image, W, 16, 10, 32, 26);
    for c in m {
        assert!(
            near(c, expected, 0.05),
            "{m:?} vs {expected} ({plain} without noise)"
        );
    }
}

#[test]
fn the_noisy_fog_scatters_the_sun_like_a_single_scattering_integral() {
    let Some(gpu) = device() else { return };
    // A black wall at the end of a slanted ray, a sun, no bounce: the camera sees the sun's light
    // scattered once, L = int sigma n(p) * albedo * phase * E * T_eye * T_sun dt, with the sun's
    // transmittance (ratio tracking on the shadow ray) through the same noise.
    let mut fog = fog([0.55, 0.65, 0.8], 60.0, 15.0);
    fog.glow = 1.0;
    let noise = clouds(0.8, 8.0);
    let g = 0.45f64;
    let sun_dir = DVec3::new(-0.25, 0.55, 0.8).normalize();
    let lamp = light(LightKind::Sun, DVec3::ZERO, -sun_dir, |_| {});
    let eye = DVec3::new(0.0, 2.0, 0.0);
    let target = DVec3::new(60.0, 10.0, 0.0);
    let wall =
        DMat4::from_translation(target) * DMat4::from_rotation_z(std::f64::consts::FRAC_PI_2);
    let scene = PtScene {
        objects: vec![PtObject::new(plane(400.0), wall, 1)],
        materials: vec![matte([0.0; 3])],
        lights: vec![lamp],
        fog: FogParams { noise, ..fog },
        ..PtScene::default()
    };
    let camera = PtCamera::look_at(eye, target, DVec3::Y, 2f64.to_radians());
    let mut o = options(W, H, 1536);
    o.bounces = 0;
    let image = render(&gpu, &scene, &camera, &o);

    let irradiance = std::f64::consts::PI * f64::from(lamp.light.radiance()[0]);
    let (steps, sun_steps) = (300, 200);
    let mut integral = 0.0;
    let mut rays = 0.0;
    for j in [15, 18, 21] {
        for i in [22, 24, 26] {
            let dir = pixel_dir(&camera, i, j);
            let length = (target - eye).length();
            let phase = (1.0 - g * g)
                / (4.0
                    * std::f64::consts::PI
                    * (1.0 + g * g - 2.0 * g * sun_dir.dot(dir)).powf(1.5));
            let dt = length / f64::from(steps);
            for s in 0..steps {
                let t = (f64::from(s) + 0.5) * dt;
                let at = eye + dir * t;
                let toward_eye = (-depth(&fog, &noise, eye, dir, t, 120)).exp();
                let toward_sun = (-depth(&fog, &noise, at, sun_dir, 200.0, sun_steps)).exp();
                integral += fog.density_at(at.y)
                    * f64::from(noise.factor(at.to_array()))
                    * phase
                    * irradiance
                    * toward_eye
                    * toward_sun
                    * dt;
            }
            rays += 1.0;
        }
    }
    integral /= rays;
    let m = mean(&image, W, 20, 14, 28, 22);
    for (c, albedo) in m.iter().zip(fog.color) {
        let expected = (integral * f64::from(albedo)) as f32;
        assert!(
            near(*c, expected, 0.06),
            "{m:?} vs {expected} (albedo {albedo})"
        );
    }
}

#[test]
fn a_patchy_fog_that_loses_no_light_is_a_white_furnace() {
    let Some(gpu) = device() else { return };
    // The white furnace of the plain fog, with clouds: delta tracking and ratio tracking agree on
    // what is a real scattering event, so no energy is made or lost whatever the noise.
    let mut fog = fog([1.0; 3], 60.0, 10.0);
    fog.glow = 1.0;
    let scene = PtScene {
        objects: vec![
            PtObject::new(plane(4000.0), DMat4::IDENTITY, 1),
            PtObject::new(
                sphere(1.0),
                DMat4::from_translation(DVec3::new(0.0, 1.0, 0.0)),
                1,
            ),
        ],
        materials: vec![matte([1.0; 3])],
        sky: [1.0; 3],
        fog: FogParams {
            noise: clouds(1.0, 6.0),
            ..fog
        },
        ..PtScene::default()
    };
    let camera = PtCamera::look_at(
        DVec3::new(0.0, 2.5, 6.0),
        DVec3::new(0.0, 1.5, 0.0),
        DVec3::Y,
        50f64.to_radians(),
    );
    let mut o = options(W, H, 512);
    o.bounces = 32;
    let image = render(&gpu, &scene, &camera, &o);
    for (y0, y1) in [(1, 6), (15, 21), (30, 35)] {
        let m = mean(&image, W, 4, y0, 44, y1);
        for c in m {
            assert!((0.95..=1.04).contains(&c), "rows {y0}..{y1}: {m:?}");
        }
    }
}

#[test]
fn no_noise_is_the_plain_fog_bit_for_bit() {
    let Some(gpu) = device() else { return };
    // `amount` 0 draws no extra random number and uses the closed forms: the same image whatever
    // the rest of the settings.
    let mut fog = fog([0.55, 0.65, 0.8], 40.0, 12.0);
    fog.glow = 1.0;
    let scene = |noise: FogNoise| PtScene {
        objects: vec![PtObject::new(plane(400.0), DMat4::IDENTITY, 1)],
        materials: vec![matte([0.5; 3])],
        lights: vec![light(
            LightKind::Sun,
            DVec3::ZERO,
            DVec3::new(0.3, -1.0, 0.2).normalize(),
            |_| {},
        )],
        sky: [0.3; 3],
        fog: FogParams { noise, ..fog },
        ..PtScene::default()
    };
    let camera = PtCamera::look_at(
        DVec3::new(0.0, 3.0, 8.0),
        DVec3::new(0.0, 2.0, 0.0),
        DVec3::Y,
        50f64.to_radians(),
    );
    let o = options(24, 18, 8);
    let plain = render(&gpu, &scene(FogNoise::default()), &camera, &o);
    let off = FogNoise {
        amount: 0.0,
        scale: 3.0,
        octaves: 5,
        seed: 99,
    };
    assert_eq!(plain, render(&gpu, &scene(off), &camera, &o));
    // And a real noise changes the picture.
    let patchy = render(&gpu, &scene(clouds(1.0, 6.0)), &camera, &o);
    assert_ne!(plain, patchy);
}
