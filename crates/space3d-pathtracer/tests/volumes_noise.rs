//! Volumes whose density is not constant (a soft edge, a noise) against closed forms computed on
//! the CPU with the same `factor`: delta tracking for what the camera sees, ratio tracking for
//! the shadow rays, the white furnace, and bit-for-bit equality when nothing varies.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_pathtracer::{
    FogNoise, PtCamera, PtMaterial, PtObject, PtScene, PtVolume, VolumeShape,
};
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

/// Optical depth of the volume along `o + t * d`, `t` in `0..length` (midpoint rule).
fn depth(v: &PtVolume, o: DVec3, d: DVec3, length: f64) -> f64 {
    let steps = 800;
    let dt = length / f64::from(steps);
    (0..steps)
        .map(|i| {
            let at = o + d * ((f64::from(i) + 0.5) * dt);
            if v.contains(at) {
                f64::from(v.density) * f64::from(v.factor(at)) * dt
            } else {
                0.0
            }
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

/// A wall facing -X at `x`.
fn wall(x: f64) -> DMat4 {
    DMat4::from_translation(DVec3::new(x, 0.0, 0.0))
        * DMat4::from_rotation_z(std::f64::consts::FRAC_PI_2)
}

fn clouds(amount: f32, scale: f32) -> FogNoise {
    FogNoise {
        amount,
        scale,
        octaves: 3,
        seed: 11,
    }
}

/// An absorbing (black albedo) volume.
fn smoke(shape: VolumeShape, at: DVec3, scale: DVec3, density: f32) -> PtVolume {
    let world = DMat4::from_translation(at)
        * DMat4::from_rotation_y(0.4)
        * DMat4::from_rotation_x(0.2)
        * DMat4::from_scale(scale);
    PtVolume {
        color: [0.0; 3],
        ..PtVolume::new(shape, world, density)
    }
}

/// What a camera at the origin looking along +X sees of a glowing wall behind `volume`, against
/// the mean of `exp(-optical depth)` over the pixels it covers.
fn wall_test(volume: PtVolume) {
    let Some(gpu) = device() else { return };
    let eye = DVec3::new(0.0, 2.0, 0.0);
    let camera = PtCamera::look_at(
        eye,
        DVec3::new(60.0, 2.0, 0.0),
        DVec3::Y,
        30f64.to_radians(),
    );
    let scene = PtScene {
        objects: vec![PtObject::new(plane(400.0), wall(60.0), 1)],
        materials: vec![glow(1.0)],
        volumes: vec![volume],
        ..PtScene::default()
    };
    let image = render(&gpu, &scene, &camera, &options(W, H, 512));
    // A sharp, constant volume of the same density and shape, over the same rays, to check that
    // the variation is what the image shows. Four blocks of pixels, each against its own
    // expectation (patches show up as differences between blocks).
    let plain = PtVolume {
        edge: 0.0,
        noise: FogNoise::default(),
        ..volume
    };
    let mut apart = 0.0f64;
    for (x0, x1, y0, y1) in [
        (10, 24, 6, 18),
        (24, 38, 6, 18),
        (10, 24, 18, 30),
        (24, 38, 18, 30),
    ] {
        let (mut sum, mut flat_sum, mut n) = (0.0, 0.0, 0.0);
        for j in y0..y1 {
            for i in x0..x1 {
                let d = pixel_dir(&camera, i, j);
                sum += (-depth(&volume, eye, d, 60.0 / d.x)).exp();
                flat_sum += (-depth(&plain, eye, d, 60.0 / d.x)).exp();
                n += 1.0;
            }
        }
        let expected = (sum / n) as f32;
        apart = apart.max((flat_sum / n - sum / n).abs());
        let seen = mean(&image, W, x0, y0, x1, y1);
        for c in seen {
            assert!(
                near(c, expected, 0.06),
                "{:?} block {x0},{y0}: {seen:?} vs {expected}",
                volume.shape
            );
        }
    }
    assert!(apart > 0.03, "a plain volume must differ: {apart}");
}

#[test]
fn a_soft_edge_thins_the_volume_towards_its_surface() {
    for shape in [VolumeShape::Sphere, VolumeShape::Box] {
        wall_test(PtVolume {
            edge: 0.8,
            ..smoke(
                shape,
                DVec3::new(30.0, 2.0, 0.0),
                DVec3::new(10.0, 6.0, 8.0),
                0.4,
            )
        });
    }
}

#[test]
fn a_density_noise_makes_patches_and_gaps() {
    wall_test(PtVolume {
        noise: clouds(1.0, 9.0),
        ..smoke(
            VolumeShape::Box,
            DVec3::new(30.0, 2.0, 1.0),
            DVec3::new(9.0, 6.0, 10.0),
            0.07,
        )
    });
}

#[test]
fn an_edge_and_a_noise_together_multiply() {
    wall_test(PtVolume {
        edge: 0.5,
        noise: clouds(0.8, 6.0),
        ..smoke(
            VolumeShape::Sphere,
            DVec3::new(30.0, 2.0, -1.0),
            DVec3::new(11.0, 7.0, 9.0),
            0.5,
        )
    });
}

#[test]
fn a_variable_volume_casts_a_shadow_of_its_optical_depth() {
    let Some(gpu) = device() else { return };
    // A matte floor lit by the sun: the shadow rays' transmittance is the product of the
    // candidates' `1 - factor / largest` (ratio tracking), `exp(-depth)` on average.
    let sun_dir = DVec3::new(0.5, 1.0, 0.3).normalize();
    let sun = light(LightKind::Sun, DVec3::ZERO, -sun_dir, |_| {});
    let volume = PtVolume {
        edge: 0.5,
        noise: clouds(0.9, 2.5),
        ..smoke(
            VolumeShape::Sphere,
            DVec3::new(0.0, 6.0, 0.0),
            DVec3::splat(3.5),
            0.5,
        )
    };
    let scene = |volumes: Vec<PtVolume>| PtScene {
        objects: vec![PtObject::new(plane(400.0), DMat4::IDENTITY, 1)],
        materials: vec![matte([0.8; 3])],
        lights: vec![sun],
        volumes,
        ..PtScene::default()
    };
    let eye = DVec3::new(0.0, 30.0, -30.0);
    let camera = PtCamera::look_at(eye, DVec3::new(3.0, 0.0, 1.8), DVec3::Y, 12f64.to_radians());
    let mut o = options(W, H, 16);
    o.bounces = 0;
    let clear = render(&gpu, &scene(vec![]), &camera, &o);
    let shadowed = render(&gpu, &scene(vec![volume]), &camera, &o);
    let (mut sum, mut n) = (0.0, 0.0);
    for j in (0..H).step_by(2) {
        for i in (0..W).step_by(2) {
            let d = pixel_dir(&camera, i, j);
            let t = -eye.y / d.y;
            let at = eye + d * t;
            sum += (-depth(&volume, eye, d, t) - depth(&volume, at, sun_dir, 100.0)).exp();
            n += 1.0;
        }
    }
    let expected = (sum / n) as f32;
    let reference = mean(&clear, W, 0, 0, W, H);
    let m = mean(&shadowed, W, 0, 0, W, H);
    for (c, r) in m.iter().zip(reference) {
        assert!(r > 0.05 && expected < 0.95, "{r} {expected}");
        assert!(
            near(*c, r * expected, 0.05),
            "{m:?} vs {} (clear {r})",
            r * expected
        );
    }
}

#[test]
fn variable_volumes_that_lose_no_light_are_a_white_furnace() {
    let Some(gpu) = device() else { return };
    let white = |shape, at: DVec3, size: f64, density, edge, noise| PtVolume {
        glow: 1.0,
        edge,
        noise,
        ..PtVolume::new(
            shape,
            DMat4::from_translation(at) * DMat4::from_scale(DVec3::splat(size)),
            density,
        )
    };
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
        fog: FogParams::default(),
        volumes: vec![
            white(
                VolumeShape::Box,
                DVec3::new(0.0, 10.0, 0.0),
                30.0,
                0.08,
                0.4,
                clouds(1.0, 8.0),
            ),
            white(
                VolumeShape::Sphere,
                DVec3::new(0.0, 2.0, -3.0),
                4.0,
                0.6,
                0.7,
                FogNoise::default(),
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
fn a_noise_that_is_off_and_no_edge_change_nothing_bit_for_bit() {
    let Some(gpu) = device() else { return };
    let sun_dir = DVec3::new(0.3, 1.0, 0.2).normalize();
    let scene = |volume: PtVolume| PtScene {
        objects: vec![PtObject::new(plane(400.0), DMat4::IDENTITY, 1)],
        materials: vec![matte([0.5; 3])],
        lights: vec![light(LightKind::Sun, DVec3::ZERO, -sun_dir, |_| {})],
        sky: [0.3; 3],
        volumes: vec![volume],
        ..PtScene::default()
    };
    let camera = PtCamera::look_at(
        DVec3::new(0.0, 3.0, 8.0),
        DVec3::new(0.0, 2.0, 0.0),
        DVec3::Y,
        50f64.to_radians(),
    );
    let world =
        DMat4::from_translation(DVec3::new(0.0, 2.0, 2.0)) * DMat4::from_scale(DVec3::splat(2.0));
    let plain = PtVolume::new(VolumeShape::Sphere, world, 0.5);
    let off = PtVolume {
        noise: clouds(0.0, 3.0),
        ..plain
    };
    let o = options(24, 18, 8);
    let reference = render(&gpu, &scene(plain), &camera, &o);
    assert_eq!(reference, render(&gpu, &scene(off), &camera, &o));
    let soft = PtVolume { edge: 0.5, ..plain };
    assert_ne!(reference, render(&gpu, &scene(soft), &camera, &o));
}
