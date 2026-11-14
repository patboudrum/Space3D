//! A planet's ring shades its own halo in the viewport (`ring_light` in `shaders/atmosphere.wgsl`):
//! the light that reaches a point of the air crosses the ring's plane once. The camera sits in the
//! ring's plane (the ring is edge on, nothing of it is drawn) so only the halo changes. The half
//! of the halo on the far side of the plane from the light is shaded, the other half is not, and
//! a light in the plane shades nothing.

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_render::{Camera, DrawObject, ViewportRenderer};
use space3d_spacekit::{PlanetKind, PlanetParams, lighting};

const RADIUS: f64 = 1.5;

fn planet(atmosphere: f32, ring: f32) -> PlanetParams {
    PlanetParams {
        atmosphere,
        clouds: 0.0,
        city_lights: 0.0,
        relief: 0.0,
        ring,
        ring_inner: 1.3,
        ring_outer: 2.6,
        ..PlanetParams::new(PlanetKind::Moon, 5)
    }
}

/// The planet with its equator tilted by `tilt` radians about the z axis (the ring's plane
/// contains the z axis, where the camera is).
fn object(planet: PlanetParams, tilt: f64) -> DrawObject {
    DrawObject {
        planet: Some(planet),
        ..DrawObject::new(
            CUBE,
            DMat4::from_translation(DVec3::new(0.0, RADIUS, 0.0))
                * DMat4::from_quat(DQuat::from_rotation_z(tilt))
                * DMat4::from_scale(DVec3::splat(RADIUS)),
        )
    }
}

/// On the z axis, level with the planet: the ring's plane contains the eye.
fn camera() -> Camera {
    Camera {
        target: DVec3::new(0.0, RADIUS, 0.0),
        distance: 7.0,
        yaw: 0.0,
        pitch: 0.0,
        ..Camera::default()
    }
}

fn key_dir() -> DVec3 {
    DVec3::from(lighting(&empty_world()).key_dir.map(f64::from))
}

/// The ring's normal when the planet is tilted by `tilt` about z.
fn normal(tilt: f64) -> DVec3 {
    DVec3::new(-tilt.sin(), tilt.cos(), 0.0)
}

/// The tilt that puts the light `elevation` radians off the ring's plane (negative: on the other
/// side), or `None` when the light cannot be that far from it.
fn tilt_for(elevation: f64) -> Option<f64> {
    let l = key_dir();
    let a = l.x.hypot(l.y);
    let phase = l.x.atan2(l.y);
    let c = elevation.sin() / a;
    (c.abs() <= 1.0).then(|| c.acos() - phase)
}

struct Shots {
    /// The bare planet (no atmosphere): where it is, and what the sky is.
    bare: Vec<u8>,
    sky: Vec<u8>,
    halo_no_ring: Vec<u8>,
    halo_ring: Vec<u8>,
}

fn shots(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    renderer: &mut ViewportRenderer,
    tilt: f64,
) -> Shots {
    let mut shot = |objects: &[DrawObject]| {
        renderer.render(&camera(), objects);
        read_rgba(device, queue, renderer.color_texture().expect("target"))
    };
    Shots {
        sky: shot(&[]),
        bare: shot(&[object(planet(0.0, 1.0), tilt)]),
        halo_no_ring: shot(&[object(planet(0.8, 0.0), tilt)]),
        halo_ring: shot(&[object(planet(0.8, 1.0), tilt)]),
    }
}

/// Light added by the halo over the sky, summed over the pixels the bare planet does not cover
/// and for which `half(x, y)` holds, with and without the ring.
fn halo_light(s: &Shots, half: impl Fn(f64, f64) -> bool) -> (f64, f64) {
    let (mut without, mut with) = (0.0, 0.0);
    for i in 0..W * H {
        let (x, y) = (i % W, i / W);
        if pixel(&s.bare, x, y) != pixel(&s.sky, x, y) {
            continue;
        }
        // Screen position relative to the planet's centre, `y` up (the camera looks along -z).
        let sx = f64::from(x) + 0.5 - f64::from(W) * 0.5;
        let sy = f64::from(H) * 0.5 - (f64::from(y) + 0.5);
        if !half(sx, sy) {
            continue;
        }
        let added = |img: &[u8]| {
            let (p, q) = (pixel(img, x, y), pixel(&s.sky, x, y));
            (0..3).map(|k| f64::from(p[k].abs_diff(q[k]))).sum::<f64>()
        };
        without += added(&s.halo_no_ring);
        with += added(&s.halo_ring);
    }
    (without, with)
}

#[test]
fn the_ring_shades_the_half_of_the_halo_away_from_the_light() {
    let Some(gpu) = device() else {
        eprintln!("no GPU adapter available; skipping");
        return;
    };
    let gpu = (&gpu.0, &gpu.1);
    let mut renderer = renderer_with_cube(gpu.0, gpu.1);
    let tilt = tilt_for(25f64.to_radians()).expect("the key light can be 25 degrees off a plane");
    let n = normal(tilt);
    let above = n.dot(key_dir()) > 0.0;
    let s = shots(gpu, &mut renderer, tilt);
    // `side` > 0: the half of the halo on the light's side of the ring's plane.
    let side = |sx: f64, sy: f64| (n.x * sx + n.y * sy) * if above { 1.0 } else { -1.0 };
    let (lit_without, lit_with) = halo_light(&s, |x, y| side(x, y) > 0.0);
    let (dark_without, dark_with) = halo_light(&s, |x, y| side(x, y) < 0.0);
    eprintln!("lit half {lit_with} / {lit_without}, dark half {dark_with} / {dark_without}");
    assert!(
        lit_without > 500.0 && dark_without > 500.0,
        "both halves have a halo: {lit_without} / {dark_without}"
    );
    assert!(
        (lit_with / lit_without - 1.0).abs() < 0.01,
        "the half on the light's side is not shaded: {lit_with} / {lit_without}"
    );
    assert!(
        dark_with < dark_without * 0.8,
        "the ring shades the other half: {dark_with} / {dark_without}"
    );
}

#[test]
fn a_light_in_the_ring_plane_shades_nothing() {
    let Some(gpu) = device() else {
        eprintln!("no GPU adapter available; skipping");
        return;
    };
    let gpu = (&gpu.0, &gpu.1);
    let mut renderer = renderer_with_cube(gpu.0, gpu.1);
    let tilt = tilt_for(0.0).expect("the key light can lie in a plane");
    assert!(normal(tilt).dot(key_dir()).abs() < 1e-6);
    let s = shots(gpu, &mut renderer, tilt);
    let (without, with) = halo_light(&s, |_, _| true);
    assert!(without > 1000.0, "there is a halo: {without}");
    assert!(
        (with / without - 1.0).abs() < 0.01,
        "an edge-on ring casts no shadow: {with} / {without}"
    );
}
