//! Many analytic lamps: one is picked by importance at each point, and the light must still be
//! the sum of all of them.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_pathtracer::{PtCamera, PtLight, PtObject, PtScene};
use space3d_spacekit::{FogParams, LightKind};

const W: u32 = 48;
const H: u32 = 36;
const ALBEDO: f32 = 0.5;

/// Pseudo-random numbers in `0..1` (a fixed sequence).
fn sequence() -> impl FnMut() -> f64 {
    let mut s = 4242u32;
    move || {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(s >> 8) / f64::from(1u32 << 24)
    }
}

/// A point lamp of radius `r`.
fn point(at: DVec3, intensity: f32, r: f32) -> PtLight {
    light(LightKind::Point, at, DVec3::NEG_Y, |l| {
        l.intensity = intensity;
        l.size = r;
    })
}

/// A `w x h` area lamp shining along `dir`.
fn area(at: DVec3, dir: DVec3, intensity: f32, w: f32, h: f32) -> PtLight {
    light(LightKind::Area, at, dir, |l| {
        l.intensity = intensity;
        l.size = w;
        l.height = h;
    })
}

/// Floor radiance at the origin under one lamp, as the tracer defines it: a ball gives
/// `radiance / r^2` times its solid angle, an area lamp `pi * radiance * cos / d^2` averaged
/// over its surface (its intensity does not grow with its size).
fn closed_form(lamp: &PtLight) -> f64 {
    let p = &lamp.light;
    let at = lamp.world.w_axis.truncate();
    let albedo = f64::from(ALBEDO);
    let i = f64::from(p.intensity);
    if at.y <= 0.0 {
        return 0.0;
    }
    match p.kind {
        LightKind::Point => {
            let r = f64::from(p.size.max(0.01));
            let d = at.length();
            let omega = 2.0 * std::f64::consts::PI * (1.0 - (1.0 - r * r / (d * d)).sqrt());
            albedo / std::f64::consts::PI * (at.y / d) * i / (r * r) * omega
        }
        LightKind::Area => {
            let shine = lamp.world.transform_vector3(DVec3::NEG_Z).normalize();
            let wx = lamp.world.transform_vector3(DVec3::X).normalize();
            let wy = (-shine).cross(wx);
            let (w, h) = (f64::from(p.size), f64::from(p.height));
            let cuts = 12;
            let mut sum = 0.0;
            for a in 0..cuts {
                for b in 0..cuts {
                    let u = (f64::from(a) + 0.5) / f64::from(cuts) - 0.5;
                    let v = (f64::from(b) + 0.5) / f64::from(cuts) - 0.5;
                    let to = at + wx * u * w + wy * v * h;
                    let d = to.length();
                    let cos_e = shine.dot(-to / d);
                    if cos_e > 0.0 {
                        sum += albedo * i * cos_e * (to.y / d) / (d * d);
                    }
                }
            }
            sum / f64::from(cuts * cuts)
        }
        LightKind::Sun => 0.0,
    }
}

fn floor_with(lights: Vec<PtLight>) -> PtScene {
    PtScene {
        objects: vec![PtObject::new(plane(60.0), DMat4::IDENTITY, 1)],
        materials: vec![matte([ALBEDO; 3])],
        lights,
        ..PtScene::default()
    }
}

/// 56 lamps: 20 balls and 12 area lamps above the floor (at different heights, distances and
/// strengths), and 24 that cannot light the point under the camera: balls and area lamps below
/// the floor, area lamps above it with their back to it.
fn crowd() -> Vec<PtLight> {
    let mut rnd = sequence();
    let mut spot = |low: f64, high: f64, sign: f64| {
        DVec3::new(
            10.0 * rnd() - 5.0,
            sign * (low + (high - low) * rnd()),
            10.0 * rnd() - 5.0,
        )
    };
    let mut lights = Vec::new();
    for k in 0..20 {
        lights.push(point(spot(2.5, 6.0, 1.0), 8.0 + 4.0 * k as f32, 0.1));
    }
    for k in 0..12 {
        let dir = DVec3::new(0.3 - 0.05 * f64::from(k), -1.0, 0.1 * f64::from(k) - 0.5);
        lights.push(area(
            spot(3.0, 6.0, 1.0),
            dir,
            30.0 + 5.0 * k as f32,
            1.2,
            0.8,
        ));
    }
    for _ in 0..8 {
        lights.push(point(spot(1.0, 5.0, -1.0), 200.0, 0.1));
    }
    for _ in 0..8 {
        lights.push(area(spot(1.0, 5.0, -1.0), DVec3::Y, 200.0, 1.0, 1.0));
    }
    for _ in 0..8 {
        lights.push(area(spot(3.0, 6.0, 1.0), DVec3::Y, 200.0, 1.0, 1.0));
    }
    lights
}

/// Relative standard deviation of the central pixels, and their mean.
fn spread(image: &[[f32; 4]]) -> (f32, f32) {
    let mut v = Vec::new();
    for y in 12..24 {
        for x in 16..32 {
            v.push(image[(y * W + x) as usize][1]);
        }
    }
    let m = v.iter().sum::<f32>() / v.len() as f32;
    let var = v.iter().map(|a| (a - m).powi(2)).sum::<f32>() / v.len() as f32;
    (var.sqrt() / m, m)
}

#[test]
fn dozens_of_lamps_light_the_floor_like_their_sum() {
    let Some(gpu) = device() else { return };
    let lights = crowd();
    let expected: f64 = lights.iter().map(closed_form).sum();
    let image = render(
        &gpu,
        &floor_with(lights),
        &top_camera(2.0, 20.0),
        &options(W, H, 512),
    );
    let (_, mean) = spread(&image);
    assert!(
        (f64::from(mean) - expected).abs() <= 0.05 * expected,
        "{mean} vs {expected}"
    );
}

#[test]
fn a_crowd_of_lamps_is_not_much_noisier_than_the_sum_of_its_parts() {
    let Some(gpu) = device() else { return };
    let image = render(
        &gpu,
        &floor_with(crowd()),
        &top_camera(2.0, 20.0),
        &options(W, H, 16),
    );
    let (noise, _) = spread(&image);
    eprintln!("relative noise at 16 samples: {noise:.4}");
    assert!(noise < 0.1, "{noise}");
}

/// `lamps` together (picked by importance) against the sum of the six images of one lamp each
/// (always sampled): the light is linear in its sources. Returns both central means.
fn together_and_apart(
    gpu: &(wgpu::Device, wgpu::Queue),
    scene: impl Fn(Vec<PtLight>) -> PtScene,
    camera: &PtCamera,
    lamps: &[PtLight],
) -> (f32, f32) {
    let all = render(gpu, &scene(lamps.to_vec()), camera, &options(W, H, 512));
    let parts = lamps
        .iter()
        .map(|l| spread(&render(gpu, &scene(vec![*l]), camera, &options(W, H, 512))).1)
        .sum();
    (spread(&all).1, parts)
}

#[test]
fn the_fog_is_lit_by_a_crowd_like_by_each_lamp_alone() {
    let Some(gpu) = device() else { return };
    // No surface normal bounds the lamps in the fog.
    let lamps: Vec<PtLight> = (0..6)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::PI / 3.0;
            point(
                DVec3::new(2.0 * a.cos(), 1.0 + 0.3 * f64::from(k), 2.0 * a.sin()),
                10.0 + 5.0 * k as f32,
                0.2,
            )
        })
        .collect();
    let scene = |lights: Vec<PtLight>| PtScene {
        lights,
        fog: FogParams {
            enabled: true,
            color: [1.0; 3],
            visibility: 6.0,
            height: 100.0,
            base: 0.0,
            glow: 0.3,
            sky: 1.0,
            rays: 0.0,
            ..FogParams::default()
        },
        ..PtScene::default()
    };
    let (whole, parts) = together_and_apart(&gpu, scene, &top_camera(3.0, 60.0), &lamps);
    assert!((whole - parts).abs() <= 0.05 * parts, "{whole} vs {parts}");
}

#[test]
fn lamps_skimming_the_horizon_still_count() {
    let Some(gpu) = device() else { return };
    // Big balls whose centres are level with, or just under, the floor: most of their light
    // comes from the part above the horizon, which a bound taken at the centre would miss.
    let lamps: Vec<PtLight> = (0..6)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::PI / 3.0;
            point(
                DVec3::new(2.5 * a.cos(), 0.4 - 0.2 * f64::from(k), 2.5 * a.sin()),
                6.0,
                0.9,
            )
        })
        .collect();
    let (whole, parts) = together_and_apart(&gpu, floor_with, &top_camera(2.0, 20.0), &lamps);
    assert!(
        parts > 0.0 && (whole - parts).abs() <= 0.05 * parts,
        "{whole} vs {parts}"
    );
}

// ---- More than 64 lamps: the point and area lamps go in a light tree ---------------------

/// `crowd()` plus 56 lit lamps more: 112 lights, so the tree is in use.
fn big_crowd() -> Vec<PtLight> {
    let mut rnd = sequence();
    let mut lights = crowd();
    for k in 0..56 {
        let at = DVec3::new(14.0 * rnd() - 7.0, 1.5 + 5.0 * rnd(), 14.0 * rnd() - 7.0);
        lights.push(if k % 3 == 0 {
            area(at, DVec3::new(0.2, -1.0, -0.1), 20.0 + k as f32, 1.0, 1.0)
        } else {
            point(at, 5.0 + k as f32, 0.15)
        });
    }
    lights
}

#[test]
fn over_sixty_four_lamps_light_the_floor_like_their_sum() {
    let Some(gpu) = device() else { return };
    let lights = big_crowd();
    assert!(lights.len() > space3d_pathtracer::MAX_LIGHTS);
    let expected: f64 = lights.iter().map(closed_form).sum();
    let image = render(
        &gpu,
        &floor_with(lights),
        &top_camera(2.0, 20.0),
        &options(W, H, 1024),
    );
    let (_, mean) = spread(&image);
    assert!(
        (f64::from(mean) - expected).abs() <= 0.05 * expected,
        "{mean} vs {expected}"
    );
}

#[test]
fn a_tree_of_lamps_is_not_much_noisier_than_a_flat_crowd() {
    let Some(gpu) = device() else { return };
    let image = render(
        &gpu,
        &floor_with(big_crowd()),
        &top_camera(2.0, 20.0),
        &options(W, H, 16),
    );
    let (noise, _) = spread(&image);
    eprintln!("relative noise at 16 samples, tree of 112 lamps: {noise:.4}");
    // A flat array of the same 112 lamps gives 0.0375 (measured with the limit raised).
    assert!(noise < 0.1, "{noise}");
}

/// 400 lamps in a wide field, more than the cut can hold: it has to keep inner nodes.
fn field() -> Vec<PtLight> {
    let mut rnd = sequence();
    (0..400)
        .map(|k| {
            let at = DVec3::new(40.0 * rnd() - 20.0, 1.0 + 4.0 * rnd(), 40.0 * rnd() - 20.0);
            if k % 4 == 0 {
                area(
                    at,
                    DVec3::new(0.1, -1.0, 0.2),
                    60.0 + (k % 7) as f32 * 20.0,
                    1.5,
                    1.0,
                )
            } else {
                point(at, 10.0 + (k % 11) as f32 * 8.0, 0.2)
            }
        })
        .collect()
}

#[test]
fn a_field_of_four_hundred_lamps_still_adds_up() {
    let Some(gpu) = device() else { return };
    let lights = field();
    let expected: f64 = lights.iter().map(closed_form).sum();
    let image = render(
        &gpu,
        &floor_with(lights),
        &top_camera(2.0, 20.0),
        &options(W, H, 1024),
    );
    let (noise, mean) = spread(&image);
    eprintln!("400 lamps: mean {mean}, expected {expected}, noise at 1024 samples {noise:.4}");
    assert!(
        (f64::from(mean) - expected).abs() <= 0.05 * expected,
        "{mean} vs {expected}"
    );
}

/// `lamps` (more than 64: the tree) against the sum of the images of its two halves (each
/// flat): the light is linear in its sources. Returns both central means.
fn tree_and_halves(
    gpu: &(wgpu::Device, wgpu::Queue),
    scene: impl Fn(Vec<PtLight>) -> PtScene,
    camera: &PtCamera,
    lamps: &[PtLight],
) -> (f32, f32) {
    let shoot = |l: &[PtLight]| {
        spread(&render(
            gpu,
            &scene(l.to_vec()),
            camera,
            &options(W, H, 512),
        ))
        .1
    };
    let (a, b) = lamps.split_at(lamps.len() / 2);
    (shoot(lamps), shoot(a) + shoot(b))
}

#[test]
fn the_fog_is_lit_by_a_tree_of_lamps_like_by_its_halves() {
    let Some(gpu) = device() else { return };
    let lamps: Vec<PtLight> = (0..70)
        .map(|k| {
            let a = f64::from(k) * 0.9;
            point(
                DVec3::new(
                    (1.0 + 0.04 * f64::from(k)) * a.cos(),
                    0.5 + 0.05 * f64::from(k),
                    (1.0 + 0.04 * f64::from(k)) * a.sin(),
                ),
                2.0 + 0.1 * k as f32,
                0.15,
            )
        })
        .collect();
    let scene = |lights: Vec<PtLight>| PtScene {
        lights,
        fog: FogParams {
            enabled: true,
            color: [1.0; 3],
            visibility: 6.0,
            height: 100.0,
            base: 0.0,
            glow: 0.3,
            sky: 1.0,
            rays: 0.0,
            ..FogParams::default()
        },
        ..PtScene::default()
    };
    let (whole, parts) = tree_and_halves(&gpu, scene, &top_camera(3.0, 60.0), &lamps);
    assert!(
        parts > 0.0 && (whole - parts).abs() <= 0.06 * parts,
        "{whole} vs {parts}"
    );
}

#[test]
fn suns_stay_sampled_beside_a_tree_of_lamps() {
    let Some(gpu) = device() else { return };
    let sun = light(
        LightKind::Sun,
        DVec3::ZERO,
        DVec3::new(0.3, -1.0, 0.2),
        |l| {
            l.intensity = 1.0;
        },
    );
    let lamps: Vec<PtLight> = big_crowd().into_iter().take(66).collect();
    let mut all = lamps.clone();
    all.push(sun);
    let cam = top_camera(2.0, 20.0);
    let shoot =
        |l: Vec<PtLight>| spread(&render(&gpu, &floor_with(l), &cam, &options(W, H, 512))).1;
    let whole = shoot(all);
    let parts = shoot(vec![sun]) + shoot(lamps[..33].to_vec()) + shoot(lamps[33..].to_vec());
    assert!(
        parts > 0.0 && (whole - parts).abs() <= 0.05 * parts,
        "{whole} vs {parts}"
    );
}
