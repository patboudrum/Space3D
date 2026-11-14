//! Other bodies shade the ground and the ring of a planet in the viewport (`eclipse` in
//! `shaders/eclipse.wgsl`, called by `planet.wgsl` and `ring.wgsl`): a moon in the way of the light
//! darkens the ground it shades, a body out of the way changes nothing, the ring of a neighbour
//! shades the ground like the planet's own, and a moon shades the planet's ring. Each test draws
//! the scene with and without the other body and sums the brightness of the pixels the planet (or
//! its ring) covers and the other body does not.

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_render::{Camera, DrawObject, ViewportRenderer};
use space3d_spacekit::{PlanetKind, PlanetParams, lighting};

type Gpu<'a> = (&'a wgpu::Device, &'a wgpu::Queue);

fn centre() -> DVec3 {
    DVec3::new(0.0, 1.5, 0.0)
}

fn key_dir() -> DVec3 {
    DVec3::from(lighting(&empty_world()).key_dir.map(f64::from))
}

/// A plain body: no halo, clouds, cities or relief, so only the light and the shadows show.
fn params(seed: u64, ring: f32, outer: f32) -> PlanetParams {
    PlanetParams {
        atmosphere: 0.0,
        clouds: 0.0,
        city_lights: 0.0,
        relief: 0.0,
        ring,
        ring_inner: 1.0,
        ring_outer: outer,
        ..PlanetParams::new(PlanetKind::Moon, seed)
    }
}

/// A body of `radius` at `at`, its ring (opacity `ring.0`, out to `ring.1` radii) tilted by `tilt`
/// about z.
fn body(at: DVec3, radius: f64, ring: (f32, f32), tilt: f64) -> DrawObject {
    DrawObject {
        planet: Some(params(9, ring.0, ring.1)),
        ..DrawObject::new(
            CUBE,
            DMat4::from_translation(at)
                * DMat4::from_quat(DQuat::from_rotation_z(tilt))
                * DMat4::from_scale(DVec3::splat(radius)),
        )
    }
}

/// The planet whose ground is measured (radius 1.5).
fn ground() -> DrawObject {
    body(centre(), 1.5, (0.0, 1.0), 0.0)
}

/// Looking at the planet from the side (the light is nearly across the view).
fn camera(distance: f64, pitch: f64) -> Camera {
    Camera {
        target: centre(),
        distance,
        yaw: 0.0,
        pitch,
        ..Camera::default()
    }
}

/// `view` = (distance, pitch) of the camera.
fn render(
    gpu: Gpu,
    renderer: &mut ViewportRenderer,
    view: (f64, f64),
    objects: &[DrawObject],
) -> Vec<u8> {
    renderer.render(&camera(view.0, view.1), objects);
    read_rgba(gpu.0, gpu.1, renderer.color_texture().expect("target"))
}

/// Brightness summed over the pixels where `shape` differs from `sky` and no image of `hidden`
/// does (what the others cover is left out of both sides of every comparison).
fn lit(img: &[u8], sky: &[u8], shape: &[u8], hidden: &[&[u8]]) -> f64 {
    let mut sum = 0.0;
    for i in 0..W * H {
        let (x, y) = (i % W, i / W);
        let covered = pixel(shape, x, y) != pixel(sky, x, y);
        if covered && hidden.iter().all(|h| pixel(h, x, y) == pixel(sky, x, y)) {
            sum += f64::from(luma(pixel(img, x, y)));
        }
    }
    sum
}

/// The ground alone and beside `others`, over the pixels of the ground that `others` leave free.
fn ground_with(gpu: Gpu, renderer: &mut ViewportRenderer, others: &[DrawObject]) -> (f64, f64) {
    let view = (6.0, 0.0);
    let sky = render(gpu, renderer, view, &[]);
    let alone = render(gpu, renderer, view, &[ground()]);
    let beside = render(gpu, renderer, view, others);
    let mut both = vec![ground()];
    both.extend_from_slice(others);
    let with = render(gpu, renderer, view, &both);
    let hidden: &[&[u8]] = &[&beside];
    (
        lit(&alone, &sky, &alone, hidden),
        lit(&with, &sky, &alone, hidden),
    )
}

macro_rules! gpu_or_skip {
    () => {{
        let Some(gpu) = device() else {
            eprintln!("no GPU adapter available; skipping");
            return;
        };
        gpu
    }};
}

#[test]
fn a_body_in_the_way_of_the_light_darkens_the_ground() {
    let gpu = gpu_or_skip!();
    let gpu = (&gpu.0, &gpu.1);
    let mut renderer = renderer_with_cube(gpu.0, gpu.1);
    let moon = body(centre() + key_dir() * 9.0, 4.0, (0.0, 1.0), 0.0);
    let (alone, with) = ground_with(gpu, &mut renderer, &[moon]);
    eprintln!("ground {with} / {alone}");
    assert!(alone > 2000.0, "the planet is lit: {alone}");
    assert!(with < alone * 0.5, "the moon shades it: {with} / {alone}");
}

#[test]
fn a_body_out_of_the_way_changes_nothing() {
    let gpu = gpu_or_skip!();
    let gpu = (&gpu.0, &gpu.1);
    let mut renderer = renderer_with_cube(gpu.0, gpu.1);
    let l = key_dir();
    // Behind the planet (away from the light), and beside the line to the light.
    let side = l.cross(DVec3::Z).normalize() * 10.0;
    for at in [centre() - l * 9.0, centre() + l * 9.0 + side] {
        let (alone, with) = ground_with(gpu, &mut renderer, &[body(at, 3.0, (0.0, 1.0), 0.0)]);
        eprintln!("ground {with} / {alone}");
        assert!(alone > 500.0, "the planet is lit: {alone}");
        assert!(
            (with / alone - 1.0).abs() < 0.01,
            "no shadow reaches it: {with} / {alone}"
        );
    }
}

/// The tilt about z that puts the light `elevation` radians off the plane of a ring.
fn tilt_for(elevation: f64) -> f64 {
    let l = key_dir();
    let a = l.x.hypot(l.y);
    (elevation.sin() / a).acos() - l.x.atan2(l.y)
}

#[test]
fn the_ring_of_another_planet_shades_the_ground() {
    let gpu = gpu_or_skip!();
    let gpu = (&gpu.0, &gpu.1);
    let mut renderer = renderer_with_cube(gpu.0, gpu.1);
    // A small body whose ring (out to 10 of its radii), tilted 55 degrees off the light, is
    // crossed at 6 radii by the line from the planet's centre to the light; the body itself, 3
    // units off that line, is out of the way.
    let tilt = tilt_for(55f64.to_radians());
    let l = key_dir();
    let normal = DVec3::new(-tilt.sin(), tilt.cos(), 0.0);
    let at = centre() + l * 6.0 - normal.cross(l).normalize() * 3.0;
    let (ball, ring) = (
        ground_with(gpu, &mut renderer, &[body(at, 0.5, (0.0, 10.0), tilt)]),
        ground_with(gpu, &mut renderer, &[body(at, 0.5, (1.0, 10.0), tilt)]),
    );
    eprintln!(
        "ground: ball {} / {}, ring {} / {}",
        ball.1, ball.0, ring.1, ring.0
    );
    assert!(
        (ball.1 / ball.0 - 1.0).abs() < 0.01,
        "the ball alone is out of the way"
    );
    assert!(ring.1 < ring.0 * 0.9, "the ring shades the ground");
}

/// A ringed planet (radius 1, ring out to 3) tilted by `tilt`, alone, and beside `others`: the
/// brightness of the pixels its ring covers and neither the planet nor `others` do.
fn ring_with(gpu: Gpu, renderer: &mut ViewportRenderer, others: &[DrawObject]) -> (f64, f64) {
    // From above, so that the ring is not edge-on.
    let view = (16.0, 0.7);
    let tilt = 0.6;
    let ringed = body(centre(), 1.0, (1.0, 3.0), tilt);
    let bare = body(centre(), 1.0, (0.0, 3.0), tilt);
    let sky = render(gpu, renderer, view, &[]);
    let alone = render(gpu, renderer, view, std::slice::from_ref(&ringed));
    let planet = render(gpu, renderer, view, &[bare]);
    let beside = render(gpu, renderer, view, others);
    let mut both = vec![ringed];
    both.extend_from_slice(others);
    let with = render(gpu, renderer, view, &both);
    let hidden: &[&[u8]] = &[&planet, &beside];
    (
        lit(&alone, &sky, &alone, hidden),
        lit(&with, &sky, &alone, hidden),
    )
}

#[test]
fn a_body_in_the_way_of_the_light_darkens_the_ring() {
    let gpu = gpu_or_skip!();
    let gpu = (&gpu.0, &gpu.1);
    let mut renderer = renderer_with_cube(gpu.0, gpu.1);
    let moon = body(centre() + key_dir() * 12.0, 5.0, (0.0, 1.0), 0.0);
    let (alone, with) = ring_with(gpu, &mut renderer, &[moon]);
    eprintln!("ring {with} / {alone}");
    assert!(alone > 500.0, "the ring is lit: {alone}");
    assert!(with < alone * 0.6, "the moon shades it: {with} / {alone}");
}

#[test]
fn a_body_out_of_the_way_leaves_the_ring_alone() {
    let gpu = gpu_or_skip!();
    let gpu = (&gpu.0, &gpu.1);
    let mut renderer = renderer_with_cube(gpu.0, gpu.1);
    let l = key_dir();
    let side = l.cross(DVec3::Z).normalize() * 14.0;
    for at in [centre() - l * 12.0, centre() + l * 12.0 + side] {
        let (alone, with) = ring_with(gpu, &mut renderer, &[body(at, 3.0, (0.0, 1.0), 0.0)]);
        eprintln!("ring {with} / {alone}");
        assert!(alone > 500.0, "the ring is lit: {alone}");
        assert!(
            (with / alone - 1.0).abs() < 0.01,
            "no shadow reaches it: {with} / {alone}"
        );
    }
}
