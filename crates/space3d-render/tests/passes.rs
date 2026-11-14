//! Headless GPU tests of the render passes (P6.5): depth, normal, emission, ID and occlusion are
//! exported next to the picture, exactly where the objects are, without touching the live view.

mod common;

use common::post_rig::*;
use common::*;
use glam::{DMat4, DVec3};
use space3d_render::{
    Camera, DEPTH_NONE, DrawObject, ExportOptions, ExportStatus, InstanceBatch, Pass, decode_depth,
    decode_id,
};
use space3d_spacekit::AoParams;

type Scene = (Camera, Vec<DrawObject>, Vec<InstanceBatch>);

const SIZE: [u32; 2] = [160, 100];

/// A cube of side 1 (id 7) with a small one beside it (id 9), floating in the empty world.
fn scene() -> Scene {
    let mut objects = lamp();
    objects[0].id = 7;
    let mut small = DrawObject::new(
        CUBE,
        DMat4::from_scale_rotation_translation(
            DVec3::splat(0.2),
            glam::DQuat::IDENTITY,
            DVec3::new(1.5, 1.0, 0.0),
        ),
    );
    small.id = 9;
    objects.push(small);
    (cam(), objects, Vec::new())
}

/// Runs a whole export of `pass` into memory.
fn run(rig: &mut Rig, pass: Pass, tile: u32, scene: Scene) -> Vec<u8> {
    let options = ExportOptions {
        tile,
        pass,
        ..ExportOptions::new(SIZE)
    };
    let mut job = rig
        .renderer
        .begin_export(&options, scene, Vec::new())
        .expect("begin");
    while let ExportStatus::Running(_) = rig.renderer.step_export(&mut job).expect("step") {}
    job.finish()
}

fn rgba(img: &[u8], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * SIZE[0] + x) * 4) as usize;
    [img[i], img[i + 1], img[i + 2], img[i + 3]]
}

fn depth_at(img: &[u8], x: u32, y: u32) -> u16 {
    let i = ((y * SIZE[0] + x) * 2) as usize;
    u16::from_be_bytes([img[i], img[i + 1]])
}

#[test]
fn the_id_pass_names_each_object_without_blending() {
    let Some(mut rig) = Rig::new() else { return };
    set_lamp(&mut rig, 1.0);
    let img = run(&mut rig, Pass::Id, 2048, scene());
    let mut seen = std::collections::BTreeSet::new();
    for px in img.as_chunks::<4>().0.iter() {
        let id = decode_id([px[0], px[1], px[2]]);
        // Alpha says whether something is there; nothing is id 0.
        assert_eq!(px[3] == 255, id != 0, "{px:?}");
        assert!(px[3] == 0 || px[3] == 255);
        seen.insert(id);
    }
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), [0, 7, 9]);
    assert_eq!(decode_id(rgba(&img, 80, 50)[..3].try_into().unwrap()), 7);
    assert_eq!(rgba(&img, 2, 2), [0, 0, 0, 0], "background");
}

#[test]
fn the_depth_pass_measures_the_distance_along_the_view_axis() {
    let Some(mut rig) = Rig::new() else { return };
    set_lamp(&mut rig, 1.0);
    let img = run(&mut rig, Pass::Depth, 2048, scene());
    assert_eq!(img.len(), (SIZE[0] * SIZE[1] * 2) as usize);
    assert_eq!(depth_at(&img, 2, 2), DEPTH_NONE, "nothing drawn");
    // The camera orbits at 8 units from the centre of the 1-unit cube: its near face is 7.3
    // to 7.7 units away along the view axis.
    let z = decode_depth(depth_at(&img, 80, 50));
    assert!((7.2..7.8).contains(&z), "z = {z}");
}

#[test]
fn the_normal_pass_gives_unit_world_normals() {
    let Some(mut rig) = Rig::new() else { return };
    set_lamp(&mut rig, 1.0);
    let img = run(&mut rig, Pass::Normal, 2048, scene());
    assert_eq!(rgba(&img, 2, 2)[3], 0, "background is transparent");
    let p = rgba(&img, 80, 50);
    assert_eq!(p[3], 255);
    let n = [0, 1, 2].map(|c| f32::from(p[c]) / 255.0 * 2.0 - 1.0);
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    assert!((length - 1.0).abs() < 0.03, "{n:?}");
    // The cube is turned 0.4 rad about the vertical: its faces stay horizontal or vertical.
    assert!(n[1].abs() < 0.2 || n[1] > 0.95, "{n:?}");
}

#[test]
fn the_emission_pass_shows_only_what_glows() {
    let Some(mut rig) = Rig::new() else { return };
    set_lamp(&mut rig, 2.0);
    let glowing = run(&mut rig, Pass::Emission, 2048, scene());
    let p = rgba(&glowing, 80, 50);
    assert!(p[0] > 240 && p[1] > 240 && p[2] > 240, "lit cube: {p:?}");
    assert_eq!(rgba(&glowing, 2, 2), [0, 0, 0, 255], "no sky in this pass");
    set_lamp(&mut rig, 0.0);
    let dark = run(&mut rig, Pass::Emission, 2048, scene());
    assert!(
        dark.as_chunks::<4>().0.iter().all(|p| p[..3] == [0, 0, 0]),
        "nothing glows"
    );
}

#[test]
fn the_occlusion_pass_darkens_creases_even_when_the_view_has_it_off() {
    let Some(mut rig) = Rig::new() else { return };
    rig.renderer.set_materials(&[]);
    rig.renderer.set_ao(&AoParams::default());
    // A slab with a cube on it: the corner where they meet is occluded.
    let slab = DrawObject::new(
        CUBE,
        DMat4::from_scale_rotation_translation(
            DVec3::new(3.0, 0.05, 3.0),
            glam::DQuat::IDENTITY,
            DVec3::new(0.0, -0.05, 0.0),
        ),
    );
    let block = DrawObject::new(
        CUBE,
        DMat4::from_scale_rotation_translation(
            DVec3::splat(0.5),
            glam::DQuat::IDENTITY,
            DVec3::new(0.0, 0.5, 0.0),
        ),
    );
    let img = run(
        &mut rig,
        Pass::Ao,
        2048,
        (cam(), vec![slab, block], Vec::new()),
    );
    assert_eq!(
        rgba(&img, 2, 2),
        [255, 255, 255, 255],
        "open sky is unoccluded"
    );
    let darkest = img.as_chunks::<4>().0.iter().map(|p| p[0]).min().unwrap();
    assert!(darkest < 235, "darkest = {darkest}");
    assert!(
        img.as_chunks::<4>()
            .0
            .iter()
            .all(|p| p[0] == p[1] && p[1] == p[2]),
        "grey"
    );
}

#[test]
fn data_passes_do_not_depend_on_the_tiling() {
    let Some(mut rig) = Rig::new() else { return };
    set_lamp(&mut rig, 1.0);
    for pass in [Pass::Id, Pass::Normal, Pass::Depth] {
        let whole = run(&mut rig, pass, 2048, scene());
        let tiled = run(&mut rig, pass, 64, scene());
        assert_eq!(whole, tiled, "{pass:?}");
    }
}

#[test]
fn exporting_passes_leaves_the_live_view_alone() {
    let Some(mut rig) = Rig::new() else { return };
    set_lamp(&mut rig, 1.0);
    let (camera, objects, _) = scene();
    let before = rig.shoot(&Default::default(), 1, &camera, &objects);
    for pass in Pass::ALL {
        let _ = run(&mut rig, pass, 2048, scene());
    }
    let after = rig.shoot(&Default::default(), 1, &camera, &objects);
    assert_eq!(before, after);
}

/// Centre pixel of the pixels of the ID pass that carry `id`.
fn centre_of(ids: &[u8], id: u32) -> Option<(u32, u32)> {
    let (mut sx, mut sy, mut n) = (0u64, 0u64, 0u64);
    for (i, px) in ids.as_chunks::<4>().0.iter().enumerate() {
        if decode_id([px[0], px[1], px[2]]) == id && px[3] == 255 {
            sx += i as u64 % u64::from(SIZE[0]);
            sy += i as u64 / u64::from(SIZE[0]);
            n += 1;
        }
    }
    (n > 0).then(|| ((sx / n) as u32, (sy / n) as u32))
}

/// A planet (id 11), a star (id 12) and a batch of instances (id 13), side by side.
fn sky_scene() -> Scene {
    use glam::{Quat, Vec3};
    use space3d_spacekit::{PlanetKind, PlanetParams, StarKind, StarParams};
    let at = |x: f64, r: f64| {
        DMat4::from_translation(DVec3::new(x, 1.0, 0.0)) * DMat4::from_scale(DVec3::splat(r))
    };
    let planet = DrawObject {
        planet: Some(PlanetParams {
            atmosphere: 0.0,
            clouds: 0.0,
            city_lights: 0.0,
            ring: 0.0,
            ..PlanetParams::new(PlanetKind::Gas, 3)
        }),
        id: 11,
        ..DrawObject::new(CUBE, at(-3.0, 1.2))
    };
    let star = DrawObject {
        star: Some(StarParams::new(StarKind::Sun, 5)),
        id: 12,
        ..DrawObject::new(CUBE, at(3.0, 0.7))
    };
    let mut batch = common::batch(
        vec![common::level(CUBE, 0.0)],
        vec![common::instance(
            DVec3::new(0.0, 1.0, 0.0),
            Quat::IDENTITY,
            Vec3::splat(0.8),
        )],
    );
    batch.id = 13;
    (cam(), vec![planet, star], vec![batch])
}

#[test]
fn planets_stars_and_instances_have_data_passes_too() {
    let Some(mut rig) = Rig::new() else { return };
    set_lamp(&mut rig, 1.0);
    let ids = run(&mut rig, Pass::Id, 2048, sky_scene());
    let [planet, star, batch] = [11, 12, 13].map(|id| centre_of(&ids, id).expect("seen"));

    let depth = run(&mut rig, Pass::Depth, 2048, sky_scene());
    let z = decode_depth(depth_at(&depth, planet.0, planet.1));
    // The disc's near surface lies between the depth of the centre and one radius before it.
    let camera = cam();
    let (_, _, forward) = camera.basis_f64();
    let centre = (DVec3::new(-3.0, 1.0, 0.0) - camera.eye()).dot(forward) as f32;
    assert!(
        (centre - 1.25..centre).contains(&z),
        "z = {z}, centre at {centre}"
    );

    let normals = run(&mut rig, Pass::Normal, 2048, sky_scene());
    for (name, (x, y)) in [("planet", planet), ("star", star), ("batch", batch)] {
        let p = rgba(&normals, x, y);
        let n = [0, 1, 2].map(|c| f32::from(p[c]) / 255.0 * 2.0 - 1.0);
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        assert!((length - 1.0).abs() < 0.03 && p[3] == 255, "{name}: {n:?}");
    }
    // A sphere's normal at the middle of its disc points back at the camera (+z, a little up).
    let p = rgba(&normals, planet.0, planet.1);
    assert!(p[2] > 200, "{p:?}");

    let light = run(&mut rig, Pass::Emission, 2048, sky_scene());
    let glow = |(x, y): (u32, u32)| u32::from(rgba(&light, x, y)[0]);
    assert!(glow(star) > 100, "the star shines: {}", glow(star));
    assert_eq!(glow(planet), 0, "a bare planet does not");
}
