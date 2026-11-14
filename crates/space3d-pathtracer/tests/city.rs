//! A demo picture of the instancing (not a check): a city of ~1300 instances of two meshes.

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_mesh::primitives;
use space3d_pathtracer::{PathTracer, PtCamera, PtMaterial, PtObject, PtScene};
use space3d_spacekit::LightKind;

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

/// `SPACE3D_PT_DUMP=<dir> cargo test -p space3d-pathtracer --test city demo_city -- --ignored`
#[test]
#[ignore = "writes a 960 x 540 picture (slow on llvmpipe)"]
fn demo_city() {
    let Some(gpu) = device() else { return };
    // 1100 towers (one cube mesh, stretched in height) and 220 glowing beacons (one thin box)
    // on a street grid, a low sun and a dusk sky: 2 meshes, ~1300 instances.
    let tower = flat(primitives::cube(1.0));
    let beacon = flat(primitives::cuboid(DVec3::new(0.4, 0.15, 0.4)));
    let mut objects = vec![PtObject::new(plane(400.0), DMat4::IDENTITY, 1)];
    let mut state = 12345u32;
    let mut next = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(state >> 8) / f64::from(1u32 << 24)
    };
    for i in 0..44 {
        for j in 0..25 {
            let (x, z) = (f64::from(i) * 3.0 - 66.0, f64::from(j) * 3.0 - 40.0);
            let h = 1.0 + next().powi(3) * 9.0;
            let turn = (next() - 0.5) * 0.2;
            let m = DMat4::from_scale_rotation_translation(
                DVec3::new(1.6, h, 1.6),
                DQuat::from_rotation_y(turn),
                DVec3::new(x, h * 0.5, z),
            );
            objects.push(PtObject::new(tower.clone(), m, 2));
            if (i + 3 * j) % 5 == 0 {
                let b = DMat4::from_translation(DVec3::new(x, h + 0.1, z));
                objects.push(PtObject::new(beacon.clone(), b, 3));
            }
        }
    }
    let scene = PtScene {
        objects,
        materials: vec![matte([0.25; 3]), matte([0.7, 0.72, 0.78]), glow(40.0)],
        lights: vec![light(
            LightKind::Sun,
            DVec3::ZERO,
            DVec3::new(-0.6, -0.35, -0.5),
            |l| {
                l.intensity = 2.5;
                l.color = [1.0, 0.75, 0.55];
            },
        )],
        sky: [0.08, 0.1, 0.18],
        ..PtScene::default()
    };
    let camera = PtCamera::look_at(
        DVec3::new(-30.0, 9.0, 38.0),
        DVec3::new(0.0, 3.0, 0.0),
        DVec3::Y,
        55f64.to_radians(),
    );
    let tracer = PathTracer::new(&gpu.0, &gpu.1);
    let mut job = tracer
        .begin(&scene, &camera, &options(960, 540, 128))
        .expect("begin");
    eprintln!(
        "{} instances, {} stored / {} drawn triangles",
        job.instance_count(),
        job.stored_triangle_count(),
        job.triangle_count()
    );
    job.finish();
    dump("p7.1e-city", &job.read_linear().expect("read"), 960);
}
