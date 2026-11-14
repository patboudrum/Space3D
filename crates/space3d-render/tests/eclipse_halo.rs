//! Other bodies shade a planet's halo in the viewport (`eclipse` in `shaders/atmosphere.wgsl`):
//! a body in the way of the light darkens the air behind it, one out of the way changes nothing,
//! and the ring of another planet shades the air like the planet's own (`ring_halo.rs`). Each
//! test lights a planet with a halo, with and without a second body, and sums what the halo adds
//! over the sky on the pixels that neither body covers.

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_render::{Camera, DrawObject, ViewportRenderer};
use space3d_spacekit::{PlanetKind, PlanetParams, lighting, ring_density};

const RADIUS: f64 = 1.5;

fn centre() -> DVec3 {
    DVec3::new(0.0, RADIUS, 0.0)
}

fn key_dir() -> DVec3 {
    DVec3::from(lighting(&empty_world()).key_dir.map(f64::from))
}

/// The planet whose halo is measured.
fn world() -> DrawObject {
    DrawObject {
        planet: Some(PlanetParams {
            atmosphere: 0.8,
            clouds: 0.0,
            city_lights: 0.0,
            relief: 0.0,
            ..PlanetParams::new(PlanetKind::Moon, 5)
        }),
        ..DrawObject::new(
            CUBE,
            DMat4::from_translation(centre()) * DMat4::from_scale(DVec3::splat(RADIUS)),
        )
    }
}

fn second(ring: f32) -> PlanetParams {
    PlanetParams {
        atmosphere: 0.0,
        clouds: 0.0,
        city_lights: 0.0,
        relief: 0.0,
        ring,
        ring_inner: 1.0,
        ring_outer: 8.0,
        ..PlanetParams::new(PlanetKind::Moon, 9)
    }
}

/// A second body without a halo, `radius` wide, with a ring tilted by `tilt` about z.
fn other(at: DVec3, radius: f64, ring: f32, tilt: f64) -> DrawObject {
    DrawObject {
        planet: Some(second(ring)),
        ..DrawObject::new(
            CUBE,
            DMat4::from_translation(at)
                * DMat4::from_quat(DQuat::from_rotation_z(tilt))
                * DMat4::from_scale(DVec3::splat(radius)),
        )
    }
}

/// Looking at the planet from the side (the light is nearly across the view).
fn camera() -> Camera {
    Camera {
        target: centre(),
        distance: 6.0,
        yaw: 0.0,
        pitch: 0.0,
        ..Camera::default()
    }
}

fn render(
    gpu: (&wgpu::Device, &wgpu::Queue),
    renderer: &mut ViewportRenderer,
    objects: &[DrawObject],
) -> Vec<u8> {
    renderer.render(&camera(), objects);
    read_rgba(gpu.0, gpu.1, renderer.color_texture().expect("target"))
}

/// Light the halo adds over the sky, summed over the pixels that the bodies in `bare` (drawn
/// without a halo) leave to the sky: `halo` is the same scene with the planet's halo. Only what
/// it adds counts: a halo out of the light still dims the sky behind it.
fn added(sky: &[u8], bare: &[Vec<u8>], halo: &[u8]) -> f64 {
    let mut sum = 0.0;
    for i in 0..W * H {
        let (x, y) = (i % W, i / W);
        if bare.iter().any(|b| pixel(b, x, y) != pixel(sky, x, y)) {
            continue;
        }
        sum += (0..3)
            .map(|k| f64::from(pixel(halo, x, y)[k].saturating_sub(pixel(sky, x, y)[k])))
            .sum::<f64>();
    }
    sum
}

/// The halo of the planet alone, and of the planet beside `others`, over the same pixels.
fn halos(
    gpu: (&wgpu::Device, &wgpu::Queue),
    renderer: &mut ViewportRenderer,
    others: &[DrawObject],
) -> (f64, f64) {
    let sky = render(gpu, renderer, &[]);
    // The planet without its halo, and every other body, hide what they cover.
    let mut bare_world = world();
    if let Some(p) = bare_world.planet.as_mut() {
        p.atmosphere = 0.0;
    }
    let bare = vec![
        render(gpu, renderer, &[bare_world]),
        render(gpu, renderer, others),
    ];
    let alone = render(gpu, renderer, &[world()]);
    let mut both = vec![world()];
    both.extend_from_slice(others);
    let with = render(gpu, renderer, &both);
    (added(&sky, &bare, &alone), added(&sky, &bare, &with))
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
fn a_body_in_the_way_of_the_light_darkens_the_halo() {
    let gpu = gpu_or_skip!();
    let gpu = (&gpu.0, &gpu.1);
    let mut renderer = renderer_with_cube(gpu.0, gpu.1);
    // Wider than the planet's shell, on the line to the light.
    let moon = other(centre() + key_dir() * 9.0, 4.0, 0.0, 0.0);
    let (alone, with) = halos(gpu, &mut renderer, &[moon]);
    eprintln!("halo {with} / {alone}");
    assert!(alone > 500.0, "the planet has a halo: {alone}");
    assert!(
        with < alone * 0.1,
        "the shadow swallows it: {with} / {alone}"
    );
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
        let (alone, with) = halos(gpu, &mut renderer, &[other(at, 3.0, 0.0, 0.0)]);
        eprintln!("halo {with} / {alone}");
        assert!(alone > 500.0, "the planet has a halo: {alone}");
        assert!(
            (with / alone - 1.0).abs() < 0.01,
            "no shadow reaches it: {with} / {alone}"
        );
    }
}

#[test]
fn a_body_in_the_way_still_counts_among_more_than_eight() {
    let gpu = gpu_or_skip!();
    let gpu = (&gpu.0, &gpu.1);
    let mut renderer = renderer_with_cube(gpu.0, gpu.1);
    // Nine small, far bodies off the line to the light, drawn before the moon that is in the way:
    // in draw order the moon would be the eleventh body and lose its shadow.
    let l = key_dir();
    let side = l.cross(DVec3::Z).normalize();
    let mut others: Vec<DrawObject> = (0..9)
        .map(|i| other(centre() + side * (80.0 + 5.0 * f64::from(i)), 0.3, 0.0, 0.0))
        .collect();
    others.push(other(centre() + l * 9.0, 4.0, 0.0, 0.0));
    let (alone, with) = halos(gpu, &mut renderer, &others);
    eprintln!("halo {with} / {alone}");
    assert!(alone > 500.0, "the planet has a halo: {alone}");
    assert!(
        with < alone * 0.1,
        "the moon still shades it: {with} / {alone}"
    );
}

/// The tilt about z that puts the light `elevation` radians off the plane of a ring.
fn tilt_for(elevation: f64) -> f64 {
    let l = key_dir();
    let a = l.x.hypot(l.y);
    (elevation.sin() / a).acos() - l.x.atan2(l.y)
}

/// The radius, in the ring's own, of its densest band (the mean opacity over a window as wide as
/// the planet's halo seen through the ring's plane).
fn densest_band() -> f64 {
    let params = second(1.0);
    let mean = |r: f64| {
        (0..=20)
            .map(|k| f64::from(ring_density(&params, (r - 1.0 + 0.1 * f64::from(k)) as f32)))
            .sum::<f64>()
    };
    (20..=70)
        .map(|k| f64::from(k) / 10.0)
        .max_by(|a, b| mean(*a).total_cmp(&mean(*b)))
        .unwrap()
}

/// A small body whose ring, tilted `tilt`, lies where the light to the planet's centre crosses it
/// in its densest band: the shadow of the ring covers the planet's halo, that of the body itself
/// (a ball of radius 0.5) does not.
fn ringed(tilt: f64, ring: f32) -> DrawObject {
    let l = key_dir();
    let normal = DVec3::new(-tilt.sin(), tilt.cos(), 0.0);
    let in_plane = normal.cross(l).normalize();
    other(
        centre() + l * 10.0 - in_plane * densest_band(),
        0.5,
        ring,
        tilt,
    )
}

#[test]
fn the_ring_of_another_planet_shades_the_halo() {
    let gpu = gpu_or_skip!();
    let gpu = (&gpu.0, &gpu.1);
    let mut renderer = renderer_with_cube(gpu.0, gpu.1);
    let tilt = tilt_for(55f64.to_radians());
    // Pixels the ring covers are left out of both: compare the same body with and without it.
    let ring = ringed(tilt, 1.0);
    let sky = render(gpu, &mut renderer, &[]);
    let mut bare_world = world();
    bare_world.planet.as_mut().unwrap().atmosphere = 0.0;
    let covered = [
        render(gpu, &mut renderer, &[bare_world]),
        render(gpu, &mut renderer, std::slice::from_ref(&ring)),
    ];
    let bare_ball = render(gpu, &mut renderer, &[world(), ringed(tilt, 0.0)]);
    let shaded = render(gpu, &mut renderer, &[world(), ring]);
    let (ball, with_ring) = (
        added(&sky, &covered, &bare_ball),
        added(&sky, &covered, &shaded),
    );
    eprintln!("halo {with_ring} / {ball}");
    assert!(ball > 500.0, "the halo is there: {ball}");
    assert!(
        with_ring < ball * 0.85,
        "the ring shades the halo: {with_ring} / {ball}"
    );
}

#[test]
fn a_ring_seen_edge_on_by_the_light_shades_nothing() {
    let gpu = gpu_or_skip!();
    let gpu = (&gpu.0, &gpu.1);
    let mut renderer = renderer_with_cube(gpu.0, gpu.1);
    let tilt = tilt_for(0.0);
    let ring = ringed(tilt, 1.0);
    let sky = render(gpu, &mut renderer, &[]);
    let mut bare_world = world();
    bare_world.planet.as_mut().unwrap().atmosphere = 0.0;
    let covered = [
        render(gpu, &mut renderer, &[bare_world]),
        render(gpu, &mut renderer, std::slice::from_ref(&ring)),
    ];
    let bare_ball = render(gpu, &mut renderer, &[world(), ringed(tilt, 0.0)]);
    let edge_on = render(gpu, &mut renderer, &[world(), ring]);
    let (ball, with_ring) = (
        added(&sky, &covered, &bare_ball),
        added(&sky, &covered, &edge_on),
    );
    eprintln!("halo {with_ring} / {ball}");
    assert!(ball > 500.0, "the halo is there: {ball}");
    assert!(
        (with_ring / ball - 1.0).abs() < 0.01,
        "an edge-on ring casts no shadow: {with_ring} / {ball}"
    );
}

#[test]
#[ignore = "writes images for a look: SPACE3D_ECLIPSE_OUT=/dir"]
fn demo_eclipse_halo() {
    let gpu = gpu_or_skip!();
    let gpu = (&gpu.0, &gpu.1);
    let Some(dir) = std::env::var_os("SPACE3D_ECLIPSE_OUT") else {
        return;
    };
    let mut renderer = renderer_with_cube(gpu.0, gpu.1);
    let moon = other(centre() + key_dir() * 9.0, 4.0, 0.0, 0.0);
    let tilt = tilt_for(55f64.to_radians());
    for (name, objects) in [
        ("alone", vec![world()]),
        ("moon", vec![world(), moon]),
        ("ring", vec![world(), ringed(tilt, 1.0)]),
    ] {
        let img = render(gpu, &mut renderer, &objects);
        let mut ppm = format!("P6\n{W} {H}\n255\n").into_bytes();
        ppm.extend(
            img.as_chunks::<4>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[1], p[2]]),
        );
        std::fs::write(std::path::Path::new(&dir).join(format!("{name}.ppm")), ppm).unwrap();
    }
}
