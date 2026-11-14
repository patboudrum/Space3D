//! Metals against closed forms: the multiple-scattering lobe of rough GGX (Kulla-Conty).

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_pathtracer::{PtMaterial, PtObject, PtScene};
use space3d_spacekit::LightKind;

const W: u32 = 48;
const H: u32 = 36;

#[test]
fn a_rough_coloured_metal_follows_the_kulla_conty_albedo() {
    let Some(gpu) = device() else { return };
    // Gold in a white furnace, seen head-on. Kulla-Conty: albedo = F0 E + F_ms (1 - E) with
    // F_ms = F_avg^2 E_avg / (1 - F_avg (1 - E_avg)) and F_avg = F0 + (1 - F0) / 21. At
    // roughness 1 the lobe has E(1) = 0.33 and E_avg = 0.41 (tabulated by `multiscatter.rs`),
    // which gives (1.0, 0.58, 0.16): the colour deepens, as a real rough metal does, and a
    // single-scattering lobe would give 0.33 of it.
    let gold = [1.0, 0.78, 0.34];
    for roughness in [0.3, 1.0] {
        let scene = PtScene {
            objects: vec![PtObject::new(sphere(1.0), DMat4::IDENTITY, 1)],
            materials: vec![PtMaterial {
                base_color: gold,
                metallic: 1.0,
                roughness,
                specular: 0.5,
                emission: [0.0; 3],
                ..PtMaterial::DEFAULT
            }],
            sky: [1.0; 3],
            ..PtScene::default()
        };
        let image = render(&gpu, &scene, &top_camera(4.0, 30.0), &options(W, H, 256));
        let m = mean(&image, W, 20, 14, 28, 22);
        for (c, base) in m.iter().zip(gold) {
            assert!(*c <= base + 0.02, "gold {roughness}: {m:?} gains energy");
        }
        assert!(m[0] > m[1] && m[1] > m[2], "gold {roughness}: {m:?}");
        if roughness == 1.0 {
            for (c, expected) in m.iter().zip([1.0, 0.58, 0.16]) {
                assert!((c - expected).abs() < 0.03, "gold 1: {m:?}");
            }
        } else {
            // A smooth metal keeps nearly all of its colour.
            for (c, base) in m.iter().zip(gold) {
                assert!(*c >= base * 0.93, "gold {roughness}: {m:?}");
            }
        }
    }
}

/// Six metal balls from mirror-smooth to fully rough, under a bright sky and a sun: without the
/// multiple-scattering lobe the rough ones turn dark and dull.
#[test]
#[ignore = "writes a picture; run by hand with SPACE3D_PT_DUMP=dir"]
fn demo_rough_metals() {
    let Some(gpu) = device() else { return };
    let roughness = [0.05, 0.2, 0.4, 0.6, 0.8, 1.0];
    let mut objects = vec![PtObject::new(
        plane(40.0),
        DMat4::from_translation(DVec3::new(0.0, -1.0, 0.0)),
        1,
    )];
    let mut materials = vec![matte([0.25; 3])];
    for (i, r) in roughness.into_iter().enumerate() {
        let x = (i as f64 - 2.5) * 2.3;
        objects.push(PtObject::new(
            sphere(1.0),
            DMat4::from_translation(DVec3::new(x, 0.0, 0.0)),
            2 + i as u32,
        ));
        materials.push(PtMaterial {
            base_color: [1.0, 0.78, 0.34],
            metallic: 1.0,
            roughness: r,
            specular: 0.5,
            emission: [0.0; 3],
            ..PtMaterial::DEFAULT
        });
    }
    let scene = PtScene {
        objects,
        materials,
        lights: vec![light(
            LightKind::Sun,
            DVec3::ZERO,
            DVec3::new(-0.4, -1.0, -0.5),
            |l| {
                l.intensity = 1.2;
                l.size = 2.0;
            },
        )],
        sky: [0.3, 0.36, 0.45],
        ..PtScene::default()
    };
    let camera = space3d_pathtracer::PtCamera::look_at(
        DVec3::new(0.0, 2.5, 11.0),
        DVec3::new(0.0, 0.0, 0.0),
        DVec3::Y,
        30f64.to_radians(),
    );
    let image = render(&gpu, &scene, &camera, &options(960, 320, 256));
    dump("rough_metals", &image, 960);
}
