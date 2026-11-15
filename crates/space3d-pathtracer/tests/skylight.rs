//! The air as a light for a mesh that stands on a planet (`air_transmit`, `direct_sky` in
//! `shaders/pathtrace_atmo.wgsl`): a flat ground lit by a sun at several heights, against an
//! independent CPU model. The ground's radiance is its diffuse weight times the sun's
//! irradiance dimmed (and reddened) by the air plus the halo integrated over the sky; the camera
//! sees it through a thin layer of air. Both the explicit sky sampling and the bounces find the
//! sky, so a double count would show as an excess here.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_pathtracer::{PtObject, PtPlanet, PtScene, RenderOptions};
use space3d_spacekit::{LightKind, PlanetKind, PlanetParams, atmosphere_shell};
use std::f64::consts::PI;

const W: u32 = 24;
const H: u32 = 24;
const COLOUR: [f32; 3] = [0.3, 0.5, 1.0];
const MIE_SHARE: f64 = 0.3;
/// The planet's radius, and the height of the ground plane above its top.
const RADIUS: f64 = 50.0;
const GROUND: f64 = 0.05;
const EYE: f64 = 0.6;

fn planet(atmosphere: f32) -> PlanetParams {
    PlanetParams {
        atmosphere,
        atmosphere_color: COLOUR,
        clouds: 0.0,
        city_lights: 0.0,
        relief: 0.0,
        ..PlanetParams::new(PlanetKind::Moon, 5)
    }
}

/// A big planet whose top is the origin, a matte ground plane `height` above it, and a sun
/// whose light comes from `to_light`.
fn scene(atmosphere: f32, height: f64, to_light: DVec3) -> PtScene {
    PtScene {
        objects: vec![PtObject::new(
            plane(400.0),
            DMat4::from_translation(DVec3::new(0.0, height, 0.0)),
            1,
        )],
        materials: vec![matte([0.5; 3]), matte([0.5; 3])],
        planets: vec![PtPlanet {
            planet: planet(atmosphere),
            world: DMat4::from_translation(DVec3::new(0.0, -RADIUS, 0.0))
                * DMat4::from_scale(DVec3::splat(RADIUS)),
            id: 0,
        }],
        lights: vec![light(LightKind::Sun, DVec3::ZERO, -to_light, |l| {
            l.intensity = 1.0;
            l.size = 0.0;
        })],
        ..PtScene::default()
    }
}

/// The shader's march (see `atmosphere_march`) with 400 steps: light scattered towards the eye
/// along the ray from `eye` (height above the planet's top) along `d`, up to `t_end`, and what
/// it lets through, per colour. The planet's centre is `RADIUS` below the origin.
fn march(eye: DVec3, d: DVec3, t_end: f64, to_light: DVec3) -> ([f64; 3], [f64; 3]) {
    let shell = f64::from(atmosphere_shell(1.0));
    let rel = (eye + DVec3::new(0.0, RADIUS, 0.0)) / RADIUS;
    let b = -rel.dot(d);
    let disc = shell * shell - (rel + d * b).length_squared();
    if disc <= 0.0 {
        return ([0.0; 3], [1.0; 3]);
    }
    let (t0, t1) = (
        (b - disc.sqrt()).max(0.0),
        (b + disc.sqrt()).min(t_end / RADIUS),
    );
    if t1 <= t0 {
        return ([0.0; 3], [1.0; 3]);
    }
    let mean = COLOUR.iter().map(|&c| f64::from(c)).sum::<f64>() / 3.0;
    let c = d.dot(to_light);
    let g = 0.76f64;
    let phase_r = 0.6 + 0.4 * c * c;
    let phase_m = (1.0 - g * g) / (1.0 + g * g - 2.0 * g * c).powf(1.5);
    let steps = 400;
    let ds = (t1 - t0) / f64::from(steps);
    let (mut light, mut trans) = ([0.0; 3], [1.0; 3]);
    for i in 0..steps {
        let pos = rel + d * (t0 + (f64::from(i) + 0.5) * ds);
        let alt = ((pos.length() - 1.0) / (shell - 1.0)).clamp(0.0, 1.0);
        let air = (1.0 - alt) * ds * 2.5 / (shell - 1.0);
        let optical_r = (-alt * 5.0).exp() * air;
        let optical_m = (-alt * 15.0).exp() * air * MIE_SHARE;
        let lit = air::sun_reach(pos, to_light, shell, COLOUR, MIE_SHARE);
        for k in 0..3 {
            light[k] += 1.3
                * lit[k]
                * trans[k]
                * (f64::from(COLOUR[k]) * phase_r * optical_r + phase_m * optical_m);
            trans[k] *= (-(f64::from(COLOUR[k]) / mean * optical_r + optical_m)).exp();
        }
    }
    (light, trans)
}

/// What the ground shows at the middle of the image, per colour, for a sun of elevation
/// `elevation` (degrees) and the diffuse weight `kd` of the ground: the model.
fn expected(elevation: f64, kd: [f64; 3]) -> [f64; 3] {
    let e = elevation.to_radians();
    let to_light = DVec3::new(0.8 * e.cos(), e.sin(), 0.6 * e.cos());
    let x = DVec3::new(0.0, GROUND, 0.0);
    // The sun, dimmed by the air.
    let (_, t_sun) = march(x, to_light, 1e30, to_light);
    let sun = e.sin().max(0.0);
    // The halo over the upper hemisphere, weighed by the cosine.
    let (n_theta, n_phi) = (90, 72);
    let mut sky = [0.0; 3];
    for i in 0..n_theta {
        let theta = (f64::from(i) + 0.5) / f64::from(n_theta) * PI / 2.0;
        for j in 0..n_phi {
            let phi = (f64::from(j) + 0.5) / f64::from(n_phi) * 2.0 * PI;
            let l = DVec3::new(
                theta.sin() * phi.cos(),
                theta.cos(),
                theta.sin() * phi.sin(),
            );
            let (halo, _) = march(x, l, 1e30, to_light);
            let w = theta.cos()
                * theta.sin()
                * (PI / 2.0 / f64::from(n_theta))
                * (2.0 * PI / f64::from(n_phi));
            (0..3).for_each(|k| sky[k] += halo[k] * w);
        }
    }
    // The thin air between the camera and the ground.
    let (cam_light, cam_trans) = march(
        DVec3::new(0.0, EYE, 0.0),
        DVec3::NEG_Y,
        EYE - GROUND,
        to_light,
    );
    let mut out = [0.0; 3];
    for k in 0..3 {
        let ground = kd[k] * (sun * t_sun[k] + sky[k] / PI);
        out[k] = cam_light[k] + cam_trans[k] * ground;
    }
    out
}

fn options_for(samples: u32) -> RenderOptions {
    RenderOptions {
        bounces: 2,
        ..options(W, H, samples)
    }
}

fn middle(image: &[[f32; 4]]) -> [f64; 3] {
    mean(image, W, 8, 8, 16, 16).map(f64::from)
}

/// The ground's diffuse weight, from the same ground lit by a sun at 45 degrees with no air.
fn diffuse_weight(gpu: &(wgpu::Device, wgpu::Queue)) -> [f64; 3] {
    let e = 45f64.to_radians();
    let to_light = DVec3::new(0.8 * e.cos(), e.sin(), 0.6 * e.cos());
    let image = render(
        gpu,
        &scene(0.0, GROUND, to_light),
        &top_camera(EYE, 10.0),
        &options_for(1),
    );
    middle(&image).map(|c| c / e.sin())
}

fn check(elevation: f64) -> ([f64; 3], [f64; 3]) {
    let gpu = device().expect("a Vulkan adapter");
    let kd = diffuse_weight(&gpu);
    let e = elevation.to_radians();
    let to_light = DVec3::new(0.8 * e.cos(), e.sin(), 0.6 * e.cos());
    let image = render(
        &gpu,
        &scene(1.0, GROUND, to_light),
        &top_camera(EYE, 10.0),
        &options_for(256),
    );
    (middle(&image), expected(elevation, kd))
}

fn assert_close(what: &str, (got, want): ([f64; 3], [f64; 3]), tolerance: f64) {
    for (k, name) in ["red", "green", "blue"].iter().enumerate() {
        let ratio = got[k] / want[k];
        eprintln!(
            "{what} ({name}): {ratio:.3} (got {:.4}, model {:.4})",
            got[k], want[k]
        );
        assert!(
            (ratio - 1.0).abs() <= tolerance,
            "{what} ({name}): got {} vs model {}",
            got[k],
            want[k]
        );
    }
}

#[test]
fn a_high_sun_lights_the_ground_with_a_little_sky() {
    if device().is_none() {
        return;
    }
    assert_close("sun at 60 degrees", check(60.0), 0.08);
}

#[test]
fn a_low_sun_is_dimmed_and_reddened_by_the_air() {
    if device().is_none() {
        return;
    }
    let (got, want) = check(4.0);
    assert_close("sun at 4 degrees", (got, want), 0.08);
    // The slant path takes the blue first: the ground is warm, unlike under a high sun.
    let (high, _) = check(60.0);
    assert!(
        got[0] / got[2] > 1.5 * high[0] / high[2],
        "red/blue {:?} at 4 degrees vs {:?} at 60",
        got[0] / got[2],
        high[0] / high[2]
    );
}

#[test]
fn after_sunset_the_ground_is_lit_by_the_sky_alone() {
    if device().is_none() {
        return;
    }
    // The sun is under the horizon: no direct light, only the twilight halo (warm, reddened at
    // the terminator). The ground is far from black although nothing but the sky lights it.
    let (got, want) = check(-3.0);
    assert!(want[0] > 0.02, "the model's twilight is not dark: {want:?}");
    assert_close("sun at -3 degrees", (got, want), 0.10);
}

#[test]
fn deep_night_is_dark_because_the_planet_shadows_the_air() {
    if device().is_none() {
        return;
    }
    // The sun is 20 degrees under the horizon: the line from every point of the (thin) air to
    // the sun runs through the planet, so almost no light is scattered (only the top of the
    // shell, far away, still sees it).
    let (got, want) = check(-20.0);
    let (noon, _) = check(60.0);
    for k in 0..3 {
        assert!(
            want[k] < 0.01 * noon[k],
            "the model's night is dark: {want:?}"
        );
        assert!(
            got[k] < 0.02 * noon[k],
            "{got:?} at -20 degrees vs {noon:?} at 60"
        );
    }
}

#[test]
fn a_ground_above_the_air_is_lit_as_before() {
    let Some(gpu) = device() else { return };
    // 20 units up is over the shell (10 thick): the sun is neither dimmed nor is there a sky.
    let e = 20f64.to_radians();
    let to_light = DVec3::new(0.8 * e.cos(), e.sin(), 0.6 * e.cos());
    let camera = top_camera(20.6, 10.0);
    let bare = render(&gpu, &scene(0.0, 20.0, to_light), &camera, &options_for(1));
    let air = render(&gpu, &scene(1.0, 20.0, to_light), &camera, &options_for(16));
    let (b, a) = (middle(&bare), middle(&air));
    for k in 0..3 {
        assert!((a[k] / b[k] - 1.0).abs() < 0.02, "{a:?} vs {b:?}");
    }
}

/// Writes `$SPACE3D_PT_DUMP/p7.1d-skylight.png`: the ground at sunset, looking towards the sun.
#[test]
#[ignore = "writes an image"]
fn demo_skylight() {
    let Some(gpu) = device() else { return };
    let e = 3f64.to_radians();
    let to_light = DVec3::new(0.0, e.sin(), -e.cos());
    let camera = space3d_pathtracer::PtCamera::look_at(
        DVec3::new(0.0, GROUND + 1.7, 0.0),
        DVec3::new(0.0, GROUND + 6.0, -40.0),
        DVec3::Y,
        80f64.to_radians(),
    );
    let (w, h) = (640, 360);
    let image = render(
        &gpu,
        &scene(1.0, GROUND, to_light),
        &camera,
        &options(w, h, 128),
    );
    dump("p7.1d-skylight", &image, w);
}
