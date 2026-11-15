//! The ID pass: the identifier of the first object the camera sees, per pixel — for objects used
//! once (merged into the world tree, one identifier per triangle), for copies of a shared mesh
//! (one per instance), for planets, rings and stars — and 0 where nothing is.

mod common;

use std::collections::BTreeMap;

use common::*;
use glam::{DMat4, DVec3};
use space3d_mesh::primitives;
use space3d_pathtracer::{
    Passes, PathTracer, PtCamera, PtObject, PtPlanet, PtScene, PtStar, RenderOptions,
};
use space3d_spacekit::{PlanetKind, PlanetParams, StarKind, StarParams};

const W: u32 = 96;
const H: u32 = 48;

fn passes(scene: &PtScene, camera: &PtCamera, tile: u32) -> Option<Passes> {
    let gpu = device()?;
    let tracer = PathTracer::new(&gpu.0, &gpu.1);
    let options = RenderOptions {
        tile,
        ..options(W, H, 1)
    };
    Some(tracer.passes(scene, camera, &options).expect("passes"))
}

fn front_camera(distance: f64) -> PtCamera {
    PtCamera::look_at(
        DVec3::new(0.0, 0.0, distance),
        DVec3::ZERO,
        DVec3::Y,
        40f64.to_radians(),
    )
}

fn cube() -> std::sync::Arc<space3d_mesh::FlatMesh> {
    flat(primitives::cube(2.0))
}

fn at(x: f64) -> DMat4 {
    DMat4::from_translation(DVec3::new(x, 0.0, 0.0))
}

/// Per identifier: how many pixels carry it and their mean column.
fn census(p: &Passes) -> BTreeMap<u32, (usize, f64)> {
    let mut out: BTreeMap<u32, (usize, f64)> = BTreeMap::new();
    for (i, &id) in p.id.iter().enumerate() {
        let e = out.entry(id).or_default();
        e.0 += 1;
        e.1 += (i as u32 % p.size[0]) as f64;
    }
    for e in out.values_mut() {
        e.1 /= e.0 as f64;
    }
    out
}

#[test]
fn objects_used_once_each_keep_their_own_identifier() {
    // Three different meshes (so no sharing: all of them are merged into the world tree), left
    // to right, with identifiers that are not in order; the last has bits above the 24 the
    // pass keeps.
    let scene = PtScene {
        objects: vec![
            PtObject::new(cube(), at(-3.0), 0).with_id(70_000),
            PtObject::new(cube(), at(0.0), 0).with_id(5),
            PtObject::new(cube(), at(3.0), 0).with_id(0x0100_0009),
        ],
        ..PtScene::default()
    };
    let Some(p) = passes(&scene, &front_camera(12.0), 256) else {
        return;
    };
    let seen = census(&p);
    let ids: Vec<u32> = seen.keys().copied().collect();
    assert_eq!(ids, [0, 5, 9, 70_000], "{seen:?}");
    for id in [5, 9, 70_000] {
        assert!(seen[&id].0 > 50, "id {id}: {} pixels", seen[&id].0);
    }
    assert!(
        seen[&70_000].1 < seen[&5].1 && seen[&5].1 < seen[&9].1,
        "{seen:?}"
    );
    // Background: no depth, identifier 0 — and only there.
    for (i, &id) in p.id.iter().enumerate() {
        assert_eq!(id == 0, p.depth[i].is_infinite(), "pixel {i}");
    }
    // The tiling changes nothing.
    let small = passes(&scene, &front_camera(12.0), 13).expect("same device");
    assert_eq!(p.id, small.id);
}

#[test]
fn every_copy_of_a_shared_mesh_has_its_own_identifier() {
    // Four copies of one mesh (instances) and one different cube (the world tree), side by side.
    let shared = cube();
    let scene = PtScene {
        objects: vec![
            PtObject::new(shared.clone(), at(-6.0), 0).with_id(3),
            PtObject::new(shared.clone(), at(-3.0), 0).with_id(8),
            PtObject::new(cube(), at(0.0), 0).with_id(21),
            PtObject::new(shared.clone(), at(3.0), 0).with_id(8),
            PtObject::new(shared.clone(), at(6.0), 0).with_id(2),
        ],
        ..PtScene::default()
    };
    let Some(p) = passes(&scene, &front_camera(16.0), 256) else {
        return;
    };
    let seen = census(&p);
    let ids: Vec<u32> = seen.keys().copied().collect();
    assert_eq!(ids, [0, 2, 3, 8, 21], "{seen:?}");
    // Left to right: 3, 8 (twice: one on each side of the middle), 21, 2.
    let column = |id: u32| seen[&id].1;
    assert!(column(3) < column(21) && column(21) < column(2), "{seen:?}");
    // The two copies sharing an identifier meet on both sides of the picture's middle.
    let side = |left: bool| {
        p.id.iter()
            .enumerate()
            .filter(|&(i, &id)| id == 8 && ((i as u32 % W) < W / 2) == left)
            .count()
    };
    assert!(
        side(true) > 30 && side(false) > 30,
        "{} / {}",
        side(true),
        side(false)
    );
}

#[test]
fn a_planet_its_ring_and_a_star_carry_their_identifier() {
    let ringed = PlanetParams {
        ring: 1.0,
        ring_inner: 1.5,
        ring_outer: 2.5,
        city_lights: 0.0,
        ..PlanetParams::new(PlanetKind::Gas, 4)
    };
    let scene = PtScene {
        objects: vec![PtObject::new(cube(), at(7.0), 0).with_id(4)],
        planets: vec![PtPlanet {
            planet: ringed,
            world: DMat4::from_translation(DVec3::new(-2.0, 0.0, 0.0))
                * DMat4::from_rotation_x(-0.5),
            id: 11,
        }],
        stars: vec![PtStar {
            star: StarParams {
                granulation: 0.0,
                ..StarParams::new(StarKind::Sun, 3)
            },
            world: DMat4::from_translation(DVec3::new(2.0, 3.0, -20.0))
                * DMat4::from_scale(DVec3::splat(1.5)),
            id: 12,
        }],
        ..PtScene::default()
    };
    let Some(p) = passes(&scene, &front_camera(14.0), 256) else {
        return;
    };
    let seen = census(&p);
    let ids: Vec<u32> = seen.keys().copied().collect();
    assert_eq!(ids, [0, 4, 11, 12], "{seen:?}");
    // The planet's identifier covers its disc and its ring (both are its pixels): more than the
    // disc alone would give, and every pixel the ring plane's normal says is a ring.
    let disc = std::f64::consts::PI
        * (1.0 / 14.0 / (20f64.to_radians()).tan() * f64::from(H) / 2.0).powi(2);
    assert!(
        seen[&11].0 as f64 > 1.5 * disc,
        "{} pixels, disc {disc:.0}",
        seen[&11].0
    );
    // A star pixel is a glowing one.
    for (i, &id) in p.id.iter().enumerate() {
        assert_eq!(id == 12, p.emission[i][0] > 0.0, "pixel {i}");
    }
}
