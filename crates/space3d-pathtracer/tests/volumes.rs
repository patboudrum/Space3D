//! Local volumes of haze against closed forms computed on the CPU: the camera's transmittance
//! (events), the shadow rays' (sun), single scattering with the volume's own albedo and phase,
//! and the white furnace.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_pathtracer::{PtCamera, PtMaterial, PtObject, PtScene, PtVolume, VolumeShape};
use space3d_spacekit::{FogParams, LightKind};

const W: u32 = 48;
const H: u32 = 36;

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

/// Length of `o + t * d`, `t` in `0..length`, inside the volume (midpoint rule on `contains`).
fn chord(v: &PtVolume, o: DVec3, d: DVec3, length: f64) -> f64 {
    let steps = 3000;
    let dt = length / f64::from(steps);
    let inside = (0..steps)
        .filter(|i| v.contains(o + d * ((f64::from(*i) + 0.5) * dt)))
        .count();
    inside as f64 * dt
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

fn fog(color: [f32; 3], visibility: f32, height: f32, glow: f32) -> FogParams {
    FogParams {
        enabled: true,
        color,
        visibility,
        height,
        base: 0.0,
        glow,
        sky: 1.0,
        rays: 0.0,
        ..FogParams::default()
    }
}

/// A wall facing -X at `x`.
fn wall(x: f64) -> DMat4 {
    DMat4::from_translation(DVec3::new(x, 0.0, 0.0))
        * DMat4::from_rotation_z(std::f64::consts::FRAC_PI_2)
}

fn blob(shape: VolumeShape, at: DVec3, scale: DVec3, turn: f64, density: f32) -> PtVolume {
    let world = DMat4::from_translation(at)
        * DMat4::from_rotation_y(turn)
        * DMat4::from_rotation_x(turn * 0.5)
        * DMat4::from_scale(scale);
    PtVolume {
        color: [0.0; 3],
        ..PtVolume::new(shape, world, density)
    }
}

#[test]
fn an_absorbing_volume_dims_a_glowing_wall_by_its_chord() {
    let Some(gpu) = device() else { return };
    // Black albedo: the camera's rays reach the wall with the probability exp(-density * chord)
    // (one event drawn per volume), whatever the shape, size and orientation.
    let eye = DVec3::new(0.0, 2.0, 0.0);
    let camera = PtCamera::look_at(
        eye,
        DVec3::new(60.0, 2.0, 0.0),
        DVec3::Y,
        30f64.to_radians(),
    );
    for volume in [
        blob(
            VolumeShape::Sphere,
            DVec3::new(30.0, 2.0, 0.0),
            DVec3::new(10.0, 6.0, 8.0),
            0.5,
            0.12,
        ),
        blob(
            VolumeShape::Box,
            DVec3::new(30.0, 2.0, 1.0),
            DVec3::new(8.0, 5.0, 9.0),
            0.7,
            0.12,
        ),
    ] {
        let scene = PtScene {
            objects: vec![PtObject::new(plane(400.0), wall(60.0), 1)],
            materials: vec![glow(1.0)],
            volumes: vec![volume],
            ..PtScene::default()
        };
        let image = render(&gpu, &scene, &camera, &options(W, H, 512));
        let (mut sum, mut n) = (0.0, 0.0);
        for j in 6..30 {
            for i in 10..38 {
                let d = pixel_dir(&camera, i, j);
                let t = chord(&volume, eye, d, 60.0 / d.x);
                sum += (-f64::from(volume.density) * t).exp();
                n += 1.0;
            }
        }
        let expected = (sum / n) as f32;
        assert!(expected < 0.8, "the volume must matter: {expected}");
        let m = mean(&image, W, 10, 6, 38, 30);
        for c in m {
            assert!(
                near(c, expected, 0.04),
                "{:?}: {m:?} vs {expected}",
                volume.shape
            );
        }
    }
}

#[test]
fn a_volume_casts_a_shadow_of_its_chord_on_the_floor() {
    let Some(gpu) = device() else { return };
    // A matte floor lit by the sun, seen from the side (the camera's rays miss the volume): the
    // shadow ray's transmittance is exp(-density * chord towards the sun).
    let sun_dir = DVec3::new(0.5, 1.0, 0.3).normalize();
    let sun = light(LightKind::Sun, DVec3::ZERO, -sun_dir, |_| {});
    let volume = blob(
        VolumeShape::Sphere,
        DVec3::new(0.0, 6.0, 0.0),
        DVec3::splat(3.0),
        0.0,
        0.3,
    );
    let scene = |volumes: Vec<PtVolume>| PtScene {
        objects: vec![PtObject::new(plane(400.0), DMat4::IDENTITY, 1)],
        materials: vec![matte([0.8; 3])],
        lights: vec![sun],
        volumes,
        ..PtScene::default()
    };
    let eye = DVec3::new(0.0, 30.0, -30.0);
    let camera = PtCamera::look_at(eye, DVec3::new(3.0, 0.0, 1.8), DVec3::Y, 12f64.to_radians());
    let mut o = options(W, H, 8);
    o.bounces = 0;
    let clear = render(&gpu, &scene(vec![]), &camera, &o);
    let shadowed = render(&gpu, &scene(vec![volume]), &camera, &o);
    let (mut sum, mut n) = (0.0, 0.0);
    for j in 0..H {
        for i in 0..W {
            let d = pixel_dir(&camera, i, j);
            let t = -eye.y / d.y;
            let at = eye + d * t;
            let seen = (-f64::from(volume.density) * chord(&volume, eye, d, t)).exp();
            let lit = (-f64::from(volume.density) * chord(&volume, at, sun_dir, 100.0)).exp();
            sum += seen * lit;
            n += 1.0;
        }
    }
    let expected = (sum / n) as f32;
    let reference = mean(&clear, W, 0, 0, W, H);
    let m = mean(&shadowed, W, 0, 0, W, H);
    for (c, r) in m.iter().zip(reference) {
        assert!(r > 0.05 && expected < 0.95, "{r} {expected}");
        assert!(
            near(*c, r * expected, 0.04),
            "{m:?} vs {} (clear {r})",
            r * expected
        );
    }
}

/// Radiance of single scattering of the sun along the camera's rays towards a black wall, by
/// quadrature: every medium (the fog, the volume) adds `density * albedo * phase * E` and both
/// transmittances count all of them.
#[test]
fn volume_and_fog_scatter_the_sun_each_with_its_own_albedo_and_phase() {
    let Some(gpu) = device() else { return };
    let sun_dir = DVec3::new(-0.25, 0.55, 0.8).normalize();
    let sun = light(LightKind::Sun, DVec3::ZERO, -sun_dir, |_| {});
    let volume = PtVolume {
        color: [0.9, 0.5, 0.2],
        glow: 1.0,
        ..PtVolume::new(
            VolumeShape::Sphere,
            DMat4::from_translation(DVec3::new(30.0, 6.0, 0.0))
                * DMat4::from_scale(DVec3::splat(14.0)),
            0.03,
        )
    };
    let eye = DVec3::new(0.0, 2.0, 0.0);
    let target = DVec3::new(60.0, 10.0, 0.0);
    let camera = PtCamera::look_at(eye, target, DVec3::Y, 2f64.to_radians());
    let hg = |g: f64, c: f64| {
        (1.0 - g * g) / (4.0 * std::f64::consts::PI * (1.0 + g * g - 2.0 * g * c).powf(1.5))
    };
    let fog = fog([0.4, 0.7, 1.0], 150.0, 40.0, 0.5);
    let (g_volume, g_fog) = (0.45, 0.225);
    for with_fog in [false, true] {
        let scene = PtScene {
            objects: vec![PtObject::new(plane(400.0), wall(60.0), 1)],
            materials: vec![matte([0.0; 3])],
            lights: vec![sun],
            fog: if with_fog { fog } else { FogParams::default() },
            volumes: vec![volume],
            ..PtScene::default()
        };
        let mut o = options(W, H, 1536);
        o.bounces = 0;
        let image = render(&gpu, &scene, &camera, &o);
        // Optical depth of every medium along `a + t d` for `t` in `0..length`.
        let depth = |a: DVec3, d: DVec3, length: f64, steps: u32| {
            let dt = length / f64::from(steps);
            (0..steps)
                .map(|i| {
                    let at = a + d * ((f64::from(i) + 0.5) * dt);
                    let fog_density = if with_fog { fog.density_at(at.y) } else { 0.0 };
                    let vol = if volume.contains(at) {
                        f64::from(volume.density)
                    } else {
                        0.0
                    };
                    (fog_density + vol) * dt
                })
                .sum::<f64>()
        };
        let irradiance = std::f64::consts::PI * f64::from(sun.light.radiance()[0]);
        let (steps, rays) = (300, 9.0);
        let mut integral = [0.0; 3];
        for j in [15, 18, 21] {
            for i in [22, 24, 26] {
                let dir = pixel_dir(&camera, i, j);
                let length = (target - eye).length();
                let dt = length / f64::from(steps);
                for s in 0..steps {
                    let t = (f64::from(s) + 0.5) * dt;
                    let at = eye + dir * t;
                    let transmitted = (-depth(eye, dir, t, 120) - depth(at, sun_dir, 1000.0, 500))
                        .exp()
                        * irradiance
                        * dt;
                    let c = sun_dir.dot(dir);
                    let fog_density = if with_fog { fog.density_at(at.y) } else { 0.0 };
                    for (k, sum) in integral.iter_mut().enumerate() {
                        let mut scattered = 0.0;
                        if volume.contains(at) {
                            scattered += f64::from(volume.density)
                                * f64::from(volume.color[k])
                                * hg(g_volume, c);
                        }
                        scattered += fog_density * f64::from(fog.color[k]) * hg(g_fog, c);
                        *sum += scattered * transmitted / rays;
                    }
                }
            }
        }
        let m = mean(&image, W, 20, 14, 28, 22);
        for (c, expected) in m.iter().zip(integral) {
            assert!(
                near(*c, expected as f32, 0.06),
                "fog {with_fog}: {m:?} vs {integral:?}"
            );
        }
    }
}

#[test]
fn volumes_that_lose_no_light_are_a_white_furnace() {
    let Some(gpu) = device() else { return };
    // The camera sits inside a big box of white haze, in a white fog, over a white floor under a
    // white sky: no medium absorbs, so every pixel is 1 whatever the events.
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
        fog: fog([1.0; 3], 80.0, 10.0, 1.0),
        volumes: vec![
            PtVolume {
                glow: 2.0,
                ..PtVolume::new(
                    VolumeShape::Box,
                    DMat4::from_translation(DVec3::new(0.0, 10.0, 0.0))
                        * DMat4::from_scale(DVec3::splat(30.0)),
                    0.06,
                )
            },
            PtVolume::new(
                VolumeShape::Sphere,
                DMat4::from_translation(DVec3::new(0.0, 2.0, -3.0))
                    * DMat4::from_scale(DVec3::splat(4.0)),
                0.4,
            ),
        ],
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
fn a_volume_no_ray_crosses_changes_nothing_bit_for_bit() {
    let Some(gpu) = device() else { return };
    // Invalid volumes are dropped and a valid one off in the distance never gets in the way:
    // no random number is drawn for it, so the image is the same to the last bit.
    let sun_dir = DVec3::new(0.3, 1.0, 0.2).normalize();
    let scene = |volumes: Vec<PtVolume>| PtScene {
        objects: vec![PtObject::new(plane(400.0), DMat4::IDENTITY, 1)],
        materials: vec![matte([0.5; 3])],
        lights: vec![light(LightKind::Sun, DVec3::ZERO, -sun_dir, |_| {})],
        sky: [0.3; 3],
        fog: fog([0.55, 0.65, 0.8], 40.0, 12.0, 1.0),
        volumes,
        ..PtScene::default()
    };
    let camera = PtCamera::look_at(
        DVec3::new(0.0, 3.0, 8.0),
        DVec3::new(0.0, 2.0, 0.0),
        DVec3::Y,
        50f64.to_radians(),
    );
    let far = DMat4::from_translation(DVec3::new(500.0, 100.0, 500.0))
        * DMat4::from_scale(DVec3::splat(5.0));
    let ok = PtVolume::new(VolumeShape::Sphere, far, 0.5);
    let invalid = [
        PtVolume {
            density: 0.0,
            ..PtVolume::new(VolumeShape::Box, DMat4::IDENTITY, 1.0)
        },
        PtVolume {
            color: [f32::NAN; 3],
            ..PtVolume::new(VolumeShape::Box, DMat4::IDENTITY, 1.0)
        },
        PtVolume::new(
            VolumeShape::Sphere,
            DMat4::from_scale(DVec3::new(1.0, 0.0, 1.0)),
            1.0,
        ),
    ];
    let o = options(24, 18, 8);
    let plain = render(&gpu, &scene(vec![]), &camera, &o);
    assert_eq!(plain, render(&gpu, &scene(invalid.to_vec()), &camera, &o));
    assert_eq!(plain, render(&gpu, &scene(vec![ok]), &camera, &o));
    // And one in the way changes the picture.
    let near = PtVolume::new(
        VolumeShape::Sphere,
        DMat4::from_translation(DVec3::new(0.0, 2.0, 2.0)) * DMat4::from_scale(DVec3::splat(2.0)),
        0.5,
    );
    assert_ne!(plain, render(&gpu, &scene(vec![near]), &camera, &o));
}
