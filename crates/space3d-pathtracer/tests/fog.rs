//! The fog as a participating medium, against closed forms and energy conservation.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_pathtracer::{PtCamera, PtMaterial, PtObject, PtScene};
use space3d_spacekit::{FogParams, LightKind};

const W: u32 = 48;
const H: u32 = 36;

/// Black surface that only emits `strength` (radiance, both sides).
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
        ..FogParams::default()
    }
}

fn near(value: f32, expected: f32, tolerance: f32) -> bool {
    (value - expected).abs() <= tolerance * expected
}

#[test]
fn a_glowing_floor_is_dimmed_by_the_transmittance_of_the_fog() {
    let Some(gpu) = device() else { return };
    // An absorbing fog (black albedo): the light that reaches the eye is exp(-optical depth),
    // with the closed form of `FogParams`, straight down and along a slope, where the density
    // changes along the ray.
    let fog = fog([0.0; 3], 20.0, 10.0);
    let scene = PtScene {
        objects: vec![PtObject::new(plane(400.0), DMat4::IDENTITY, 1)],
        materials: vec![glow(1.0)],
        fog,
        ..PtScene::default()
    };
    for eye in [DVec3::new(0.0, 20.0, 0.0), DVec3::new(0.0, 6.0, 12.0)] {
        let up = if eye.x == 0.0 && eye.z == 0.0 {
            DVec3::NEG_Z
        } else {
            DVec3::Y
        };
        let camera = PtCamera::look_at(eye, DVec3::ZERO, up, 4f64.to_radians());
        let image = render(&gpu, &scene, &camera, &options(W, H, 512));
        let dir = (DVec3::ZERO - eye).normalize();
        let expected = fog.transmittance(eye.y, dir.y, eye.length()) as f32;
        let m = mean(&image, W, 20, 14, 28, 22);
        for c in m {
            assert!(near(c, expected, 0.05), "{eye:?}: {m:?} vs {expected}");
        }
    }
}

#[test]
fn the_fog_scatters_the_sun_like_a_single_scattering_integral() {
    let Some(gpu) = device() else { return };
    // A black wall at the end of a slanted ray, a sun, no bounce: all the camera sees is the sun's
    // light scattered once in the haze, L = int sigma * albedo * phase * E * T_eye * T_sun dt.
    let mut fog = fog([0.55, 0.65, 0.8], 60.0, 15.0);
    fog.glow = 1.0;
    let g = 0.45f64;
    // On the camera's side of the wall, so that it does not shade the haze from the sun.
    let sun_dir = DVec3::new(-0.25, 0.55, 0.8).normalize();
    let lamp = light(LightKind::Sun, DVec3::ZERO, -sun_dir, |_| {});
    let eye = DVec3::new(0.0, 2.0, 0.0);
    let wall = DMat4::from_translation(DVec3::new(60.0, 10.0, 0.0))
        * DMat4::from_rotation_z(std::f64::consts::FRAC_PI_2);
    let scene = PtScene {
        objects: vec![PtObject::new(plane(400.0), wall, 1)],
        materials: vec![matte([0.0; 3])],
        lights: vec![lamp],
        fog,
        ..PtScene::default()
    };
    let target = DVec3::new(60.0, 10.0, 0.0);
    let camera = PtCamera::look_at(eye, target, DVec3::Y, 2f64.to_radians());
    let mut o = options(W, H, 1024);
    o.bounces = 0;
    let image = render(&gpu, &scene, &camera, &o);

    let dir = (target - eye).normalize();
    let length = (target - eye).length();
    let irradiance = std::f64::consts::PI * f64::from(lamp.light.radiance()[0]);
    let cos = sun_dir.dot(dir);
    let phase =
        (1.0 - g * g) / (4.0 * std::f64::consts::PI * (1.0 + g * g - 2.0 * g * cos).powf(1.5));
    let steps = 4000;
    let dt = length / steps as f64;
    let mut integral = 0.0;
    for i in 0..steps {
        let t = (f64::from(i) + 0.5) * dt;
        let y = eye.y + dir.y * t;
        let toward_eye = (-fog.optical_depth(eye.y, dir.y, t)).exp();
        let toward_sun = (-fog.optical_depth(y, sun_dir.y, 1e7)).exp();
        integral += fog.density_at(y) * phase * irradiance * toward_eye * toward_sun * dt;
    }
    let m = mean(&image, W, 20, 14, 28, 22);
    for (c, albedo) in m.iter().zip(fog.color) {
        let expected = (integral * f64::from(albedo)) as f32;
        assert!(
            near(*c, expected, 0.04),
            "{m:?} vs {expected} (albedo {albedo})"
        );
    }
}

#[test]
fn a_fog_that_loses_no_light_is_a_white_furnace() {
    let Some(gpu) = device() else { return };
    // Sky of radiance 1 above a white floor and ball, white (albedo 1) fog in between: every
    // complete path ends on the sky, a white surface or a scattering event with weight 1, so
    // the picture is 1 everywhere whatever the density and the phase function.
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
        fog,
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
    // Sky and haze (top), ball (middle), floor (bottom).
    for (y0, y1) in [(1, 6), (15, 21), (30, 35)] {
        let m = mean(&image, W, 4, y0, 44, y1);
        for c in m {
            assert!((0.96..=1.03).contains(&c), "rows {y0}..{y1}: {m:?}");
        }
    }
}

#[test]
fn the_light_a_glowing_shell_sends_through_the_fog_is_sampled_with_the_phase_function() {
    let Some(gpu) = device() else { return };
    // The same furnace inside a glowing shell, where the light reaches the fog only through the
    // explicit sampling of the glowing triangles: its phase function, its transmittance and its
    // weight against the phase sampling must all agree for the sum to stay 1.
    for glow_amount in [0.0, 1.0, 2.0] {
        let mut fog = fog([1.0; 3], 15.0, 1e6);
        fog.glow = glow_amount;
        let scene = PtScene {
            objects: vec![
                PtObject::new(sphere(1.0), DMat4::IDENTITY, 1),
                PtObject::new(sphere(20.0), DMat4::IDENTITY, 2),
            ],
            materials: vec![matte([1.0; 3]), glow(1.0)],
            fog,
            ..PtScene::default()
        };
        let camera = PtCamera::look_at(
            DVec3::new(0.0, 0.0, 6.0),
            DVec3::ZERO,
            DVec3::Y,
            40f64.to_radians(),
        );
        let mut o = options(W, H, 512);
        o.bounces = 48;
        let image = render(&gpu, &scene, &camera, &o);
        for (x0, x1) in [(22, 26), (2, 8)] {
            let m = mean(&image, W, x0, 16, x1, 20);
            for c in m {
                assert!(
                    (0.95..=1.04).contains(&c),
                    "glow {glow_amount}, x {x0}: {m:?}"
                );
            }
        }
    }
}

/// A hall under a roof with a gap, the sun behind it: the haze lit through the gap forms a shaft.
fn hall(roof: bool) -> PtScene {
    let slab = |x: f64| {
        PtObject::new(
            plane(20.0),
            DMat4::from_translation(DVec3::new(x, 8.0, 0.0)),
            2,
        )
    };
    let mut objects = vec![PtObject::new(plane(300.0), DMat4::IDENTITY, 1)];
    if roof {
        objects.extend([slab(-13.0), slab(13.0)]);
    }
    let mut fog = fog([0.85, 0.9, 1.0], 45.0, 12.0);
    fog.glow = 1.5;
    PtScene {
        objects,
        materials: vec![matte([0.12; 3]), matte([0.02; 3])],
        lights: vec![light(
            LightKind::Sun,
            DVec3::ZERO,
            -DVec3::new(0.3, 0.75, -0.6),
            |l| l.intensity = 1.5,
        )],
        fog,
        ..PtScene::default()
    }
}

#[test]
fn shadows_cut_light_shafts_in_the_haze() {
    let Some(gpu) = device() else { return };
    let camera = PtCamera::look_at(
        DVec3::new(0.0, 3.0, 14.0),
        DVec3::new(0.0, 4.0, 0.0),
        DVec3::Y,
        60f64.to_radians(),
    );
    let (w, h) = (480, 270);
    let mut o = options(w, h, 256);
    o.bounces = 4;
    let shafts = render(&gpu, &hall(true), &camera, &o);
    let open = render(&gpu, &hall(false), &camera, &o);
    dump("p7.3-light-shafts", &shafts, w);
    dump("p7.3-open-haze", &open, w);
    // Haze brightness under the roof relative to the same view without it: the halo around the
    // sun is in both and cancels, what is left is the share of the sun the roof lets through.
    let share = |x0: u32, x1: u32| {
        let a = mean(&shafts, w, x0, 132, x1, 164)[1];
        let b = mean(&open, w, x0, 132, x1, 164)[1];
        a / b
    };
    let (left, shaft, right) = (share(16, 80), share(208, 256), share(400, 464));
    eprintln!("share of the sun's light: left {left}, shaft {shaft}, right {right}");
    assert!(shaft > 1.3 * left.max(right), "{left} {shaft} {right}");
}
