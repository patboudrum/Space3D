//! The ambient occlusion pass: traced rays against closed-form answers (a wall beside the
//! point, a sphere above it, a closed room), white background, and the tiling changing nothing.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_mesh::primitives;
use space3d_pathtracer::{
    AoOptions, PathTracer, PtCamera, PtObject, PtPlanet, PtScene, RenderOptions,
};
use space3d_spacekit::{PlanetKind, PlanetParams};

/// Rays per pixel of the one-pixel probes: the mean's standard deviation is below 0.008.
const RAYS: u32 = 4096;
const TOLERANCE: f32 = 0.025;

fn ao(scene: &PtScene, camera: &PtCamera, options: RenderOptions, radius: f32) -> Option<Vec<f32>> {
    ao_with(
        scene,
        camera,
        options,
        AoOptions {
            radius,
            ..AoOptions::default()
        },
    )
}

fn ao_with(
    scene: &PtScene,
    camera: &PtCamera,
    options: RenderOptions,
    ao: AoOptions,
) -> Option<Vec<f32>> {
    let gpu = device()?;
    let tracer = PathTracer::new(&gpu.0, &gpu.1);
    Some(
        tracer
            .ambient_occlusion(scene, camera, &options, &ao)
            .expect("ao"),
    )
}

/// One pixel, so narrow a view that it sees the point under the camera and nothing else.
fn probe(eye: DVec3) -> PtCamera {
    PtCamera::look_at(eye, DVec3::ZERO, DVec3::NEG_Z, 0.1f64.to_radians())
}

fn one_pixel() -> RenderOptions {
    options(1, 1, RAYS)
}

fn floor() -> PtObject {
    PtObject::new(plane(800.0), DMat4::IDENTITY, 0)
}

/// Cosine-weighted share of the hemisphere beyond a plane `c` (in units of the radius) from the
/// point, which the wall blocks: the disc's circular segment (cosine sampling projects the
/// hemisphere onto a uniform disc).
fn open_beside_wall(c: f32) -> f32 {
    if c >= 1.0 {
        return 1.0;
    }
    1.0 - (c.acos() - c * (1.0 - c * c).sqrt()) / std::f32::consts::PI
}

fn wall_at(x: f64) -> PtObject {
    PtObject::new(
        plane(800.0),
        DMat4::from_translation(DVec3::new(x, 0.0, 0.0))
            * DMat4::from_rotation_z(std::f64::consts::FRAC_PI_2),
        0,
    )
}

#[test]
fn a_wall_beside_the_point_blocks_the_cosine_share_the_radius_lets_through() {
    // A floor and an endless wall 0.5 away: closed-form for any radius.
    let scene = PtScene {
        objects: vec![floor(), wall_at(0.5)],
        ..PtScene::default()
    };
    let camera = probe(DVec3::new(0.0, 50.0, 0.0));
    let Some(unbounded) = ao(&scene, &camera, one_pixel(), 100.0) else {
        return;
    };
    let bounded = ao(&scene, &camera, one_pixel(), 1.0).expect("gpu");
    let short = ao(&scene, &camera, one_pixel(), 0.4).expect("gpu");
    let (e_far, e_near) = (open_beside_wall(0.005), open_beside_wall(0.5));
    assert!((unbounded[0] - e_far).abs() < TOLERANCE, "{unbounded:?}");
    assert!((bounded[0] - e_near).abs() < TOLERANCE, "{bounded:?}");
    // The wall is beyond the radius: not one ray may see it.
    assert_eq!(short[0], 1.0);
    // Intensity raises the same measurement to a power (same seed, same rays).
    let squared = ao_with(
        &scene,
        &camera,
        one_pixel(),
        AoOptions {
            radius: 1.0,
            intensity: 2.0,
        },
    )
    .expect("gpu");
    assert!((squared[0] - bounded[0] * bounded[0]).abs() < 1e-5);
}

#[test]
fn a_sphere_above_the_point_blocks_its_cosine_weighted_solid_angle() {
    // A unit sphere centred 2 above the floor point: it hides `(R / h)²` of the cosine-weighted
    // hemisphere, here a quarter. Seen from the side, past the sphere.
    let sphere = PtPlanet {
        planet: PlanetParams {
            ring: 0.0,
            ..PlanetParams::new(PlanetKind::Gas, 1)
        },
        world: DMat4::from_translation(DVec3::new(0.0, 2.0, 0.0)),
        id: 0,
    };
    let scene = PtScene {
        objects: vec![floor()],
        planets: vec![sphere],
        ..PtScene::default()
    };
    let camera = PtCamera::look_at(
        DVec3::new(0.0, 6.0, 12.0),
        DVec3::ZERO,
        DVec3::Y,
        0.1f64.to_radians(),
    );
    let Some(under) = ao(&scene, &camera, one_pixel(), 10.0) else {
        return;
    };
    assert!((under[0] - 0.75).abs() < TOLERANCE, "{under:?}");
    // The sphere is 1 away at the nearest: a shorter ray sees the floor open.
    let short = ao(&scene, &camera, one_pixel(), 0.9).expect("gpu");
    assert_eq!(short[0], 1.0);
}

#[test]
fn open_ground_and_the_sky_are_white() {
    let scene = PtScene {
        objects: vec![PtObject::new(plane(2.0), DMat4::IDENTITY, 0)],
        ..PtScene::default()
    };
    // Wider than the plane: the corners see the sky (nothing hit = white), the plane is open.
    let camera = top_camera(8.0, 40.0);
    let Some(image) = ao(&scene, &camera, options(24, 18, 16), 5.0) else {
        return;
    };
    assert!(image.iter().all(|&v| v == 1.0), "a pixel is not open");
}

#[test]
fn a_closed_room_is_dark_until_the_radius_stops_short_of_its_walls() {
    // Seen from inside: every ray from a wall meets another wall within a room's width, and a
    // short radius leaves flat walls open (no facet shadows itself).
    let room = flat(primitives::cuboid(DVec3::splat(6.0)));
    let scene = PtScene {
        objects: vec![PtObject::new(room, DMat4::IDENTITY, 0)],
        ..PtScene::default()
    };
    let camera = PtCamera::look_at(DVec3::ZERO, DVec3::NEG_Z, DVec3::Y, 0.5);
    let Some(closed) = ao(&scene, &camera, options(16, 12, 32), 100.0) else {
        return;
    };
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
    // The view is the middle of one wall, far from every edge: all the hemisphere is inside the
    // room, so every ray ends on a wall (the few that skim along it are the "nearly").
    assert!(mean(&closed) < 0.02, "{}", mean(&closed));
    let short = ao(&scene, &camera, options(16, 12, 32), 0.01).expect("gpu");
    assert!(short.iter().all(|&v| v == 1.0), "a flat wall shades itself");
}

#[test]
fn the_tiling_changes_nothing() {
    let sphere = PtPlanet {
        planet: PlanetParams {
            ring: 0.0,
            ..PlanetParams::new(PlanetKind::Gas, 2)
        },
        world: DMat4::from_translation(DVec3::new(0.0, 1.5, 0.0)),
        id: 0,
    };
    let scene = PtScene {
        objects: vec![floor()],
        planets: vec![sphere],
        ..PtScene::default()
    };
    let camera = PtCamera::look_at(
        DVec3::new(0.0, 4.0, 7.0),
        DVec3::new(0.0, 0.5, 0.0),
        DVec3::Y,
        50f64.to_radians(),
    );
    let tiled = |tile| RenderOptions {
        tile,
        ..options(40, 30, 8)
    };
    let Some(whole) = ao(&scene, &camera, tiled(256), 3.0) else {
        return;
    };
    let pieces = ao(&scene, &camera, tiled(7), 3.0).expect("gpu");
    assert_eq!(whole, pieces, "tile size changed a pixel");
    // And it is a picture, not a constant: floor under the sphere darker than the open floor.
    let (min, max) = whole
        .iter()
        .fold((1.0f32, 0.0f32), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    assert!(min < 0.7 && max > 0.99, "{min} .. {max}");
}
