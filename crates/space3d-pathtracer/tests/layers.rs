//! Material layers against closed forms: clear coat, checker, emission map (seen and as a
//! light), procedural hull.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_pathtracer::{PtEmissionMap, PtHull, PtMaterial, PtObject, PtScene};
use space3d_spacekit::LightKind;

const W: u32 = 48;
const H: u32 = 36;

fn one_plane(material: PtMaterial, sky: f32) -> PtScene {
    PtScene {
        objects: vec![PtObject::new(plane(40.0), DMat4::IDENTITY, 1)],
        materials: vec![material],
        sky: [sky; 3],
        ..PtScene::default()
    }
}

fn centre(image: &[[f32; 4]]) -> f32 {
    mean(image, W, 18, 13, 30, 23)[0]
}

#[test]
fn a_clear_coat_over_black_reflects_four_percent_of_the_sky() {
    let Some(gpu) = device() else { return };
    // Black base, nothing but the coat: the sky is reflected by the 4 % layer, scaled by its
    // strength, whatever the base is (a mirror-smooth coat at normal incidence: albedo = F0).
    let black = PtMaterial {
        base_color: [0.0; 3],
        specular: 0.0,
        ..PtMaterial::DEFAULT
    };
    let camera = top_camera(4.0, 30.0);
    for (coat, expected) in [(0.0, 0.0), (1.0, 0.04), (0.5, 0.02)] {
        let scene = one_plane(
            PtMaterial {
                clearcoat: coat,
                clearcoat_roughness: 0.05,
                ..black
            },
            1.0,
        );
        let image = render(&gpu, &scene, &camera, &options(W, H, 64));
        let got = centre(&image);
        assert!(
            (got - expected).abs() < 0.1 * expected + 2e-3,
            "coat {coat}: {got} instead of {expected}"
        );
    }
}

#[test]
fn a_coated_white_diffuse_does_not_gain_energy() {
    let Some(gpu) = device() else { return };
    // White furnace: base + coat together return what falls on them, not more, not much less.
    for (coat, rough) in [(1.0, 0.05), (1.0, 0.5), (0.5, 0.2)] {
        let scene = PtScene {
            objects: vec![PtObject::new(sphere(1.0), DMat4::IDENTITY, 1)],
            materials: vec![PtMaterial {
                base_color: [1.0; 3],
                roughness: 0.8,
                specular: 0.0,
                clearcoat: coat,
                clearcoat_roughness: rough,
                ..PtMaterial::DEFAULT
            }],
            sky: [1.0; 3],
            ..PtScene::default()
        };
        let image = render(&gpu, &scene, &top_camera(4.0, 30.0), &options(W, H, 256));
        let got = mean(&image, W, 20, 14, 28, 22);
        for c in got {
            assert!((0.9..=1.02).contains(&c), "coat {coat} / {rough}: {got:?}");
        }
    }
}

#[test]
fn a_coat_adds_a_sharp_highlight_over_a_rough_base() {
    let Some(gpu) = device() else { return };
    // A sun on a rough dark plane, seen at the mirror angle somewhere in the picture: with a
    // glossy coat there is a small, bright highlight; without it nothing comes close.
    let build = |coat: f32| PtScene {
        objects: vec![PtObject::new(plane(40.0), DMat4::IDENTITY, 1)],
        materials: vec![PtMaterial {
            base_color: [0.1; 3],
            roughness: 0.9,
            specular: 0.0,
            clearcoat: coat,
            clearcoat_roughness: 0.15,
            ..PtMaterial::DEFAULT
        }],
        lights: vec![light(
            LightKind::Sun,
            DVec3::ZERO,
            DVec3::new(0.0, -1.0, -0.2),
            |l| {
                l.intensity = 3.0;
                l.size = 2.0;
            },
        )],
        ..PtScene::default()
    };
    let camera = top_camera(4.0, 40.0);
    let peak = |coat| {
        let image = render(&gpu, &build(coat), &camera, &options(W, H, 128));
        image.iter().map(|p| p[0]).fold(0.0f32, f32::max)
    };
    let (bare, coated) = (peak(0.0), peak(1.0));
    assert!(
        coated > 10.0 * bare,
        "peak {coated} against {bare} without coat"
    );
}

#[test]
fn the_checker_darkens_every_other_cell() {
    let Some(gpu) = device() else { return };
    let scene = one_plane(
        PtMaterial {
            base_color: [0.5; 3],
            roughness: 1.0,
            specular: 0.0,
            checker: true,
            uv_scale: 1.0,
            ..PtMaterial::DEFAULT
        },
        1.0,
    );
    let image = render(&gpu, &scene, &top_camera(3.0, 40.0), &options(64, 48, 32));
    let (mut dark, mut bright) = ((0.0, 0), (0.0, 0));
    for p in &image {
        let slot = if p[0] < 0.35 { &mut dark } else { &mut bright };
        slot.0 += p[0];
        slot.1 += 1;
    }
    assert!(dark.1 > 300 && bright.1 > 300, "{} / {}", dark.1, bright.1);
    let ratio = (dark.0 / dark.1 as f32) / (bright.0 / bright.1 as f32);
    assert!((ratio - 0.4).abs() < 0.04, "dark / bright = {ratio}");
}

fn windows(strength: f32, lit: f32, cell: f32) -> PtMaterial {
    PtMaterial {
        base_color: [0.0; 3],
        specular: 0.0,
        emission: [strength; 3],
        emission_map: PtEmissionMap {
            pattern: 2,
            cell_size: cell,
            aspect: 1.0,
            fill: 0.6,
            lit,
            variation: 0.0,
            seed: 5,
        },
        ..PtMaterial::DEFAULT
    }
}

#[test]
fn a_window_grid_shows_its_share_of_the_emission() {
    let Some(gpu) = device() else { return };
    let camera = top_camera(6.0, 40.0);
    // fill^2 * lit of the cells glow: 0.36 * 0.5 = 18 % of the emission, on average.
    let scene = one_plane(windows(4.0, 0.5, 0.2), 0.0);
    let image = render(&gpu, &scene, &camera, &options(160, 120, 16));
    let got = mean(&image, 160, 20, 15, 140, 105)[0];
    assert!(
        (got - 4.0 * 0.18).abs() < 0.12 * 0.72,
        "mean {got} instead of 0.72"
    );
    // The lit windows are as bright as the emission itself, the rest is dark.
    let top = image.iter().map(|p| p[0]).fold(0.0f32, f32::max);
    let low = image.iter().filter(|p| p[0] < 0.1).count();
    assert!((top - 4.0).abs() < 0.05, "brightest {top}");
    assert!(low > image.len() / 2);
    // Nothing is lit: no light at all.
    let off = render(
        &gpu,
        &one_plane(windows(4.0, 0.0, 0.2), 0.0),
        &camera,
        &options(W, H, 8),
    );
    assert!(off.iter().all(|p| p[0] < 1e-4));
}

#[test]
fn a_window_wall_lights_the_floor_like_its_average_glow() {
    let Some(gpu) = device() else { return };
    // A floor under a ceiling of windows. The emitter is sampled explicitly (the pattern
    // evaluated at the point drawn, MIS against the floor's own bounces): the floor's
    // brightness must be that of a ceiling glowing evenly with the pattern's average.
    let build = |ceiling: PtMaterial| PtScene {
        objects: vec![
            PtObject::new(plane(40.0), DMat4::IDENTITY, 1),
            PtObject::new(
                plane(6.0),
                DMat4::from_translation(DVec3::new(0.0, 1.5, 0.0)),
                2,
            ),
        ],
        materials: vec![matte([0.6; 3]), ceiling],
        ..PtScene::default()
    };
    // Many small cells: the average over the cells the floor sees is then steady.
    let map = windows(4.0, 0.5, 0.05);
    let evenly = PtMaterial {
        emission_map: PtEmissionMap::SOLID,
        emission: [4.0 * map.emission_map.mean(); 3],
        ..map
    };
    let camera = top_camera(0.8, 40.0);
    let spots = |ceiling| {
        let image = render(&gpu, &build(ceiling), &camera, &options(W, H, 192));
        mean(&image, W, 12, 9, 36, 27)[0]
    };
    let (patterned, even) = (spots(map), spots(evenly));
    assert!(even > 0.2, "the floor is lit: {even}");
    assert!(
        (patterned - even).abs() < 0.07 * even,
        "windows {patterned} against even glow {even}"
    );
}

fn hull(set: impl FnOnce(&mut PtHull)) -> PtMaterial {
    let mut h = PtHull::OFF;
    h.plate_size = 0.5;
    set(&mut h);
    PtMaterial {
        base_color: [0.6; 3],
        roughness: 1.0,
        specular: 0.0,
        hull: h,
        ..PtMaterial::DEFAULT
    }
}

#[test]
fn a_hull_cuts_the_surface_into_plates_wears_and_dirties_it() {
    let Some(gpu) = device() else { return };
    let camera = top_camera(3.0, 40.0);
    let run = |material| {
        let image = render(
            &gpu,
            &one_plane(material, 1.0),
            &camera,
            &options(96, 72, 24),
        );
        let m = image.iter().map(|p| p[0]).sum::<f32>() / image.len() as f32;
        let low = image.iter().map(|p| p[0]).fold(f32::MAX, f32::min);
        (m, low, image)
    };
    let (flat_mean, flat_low, flat) = run(hull(|_| {}));
    assert!(flat_low > 0.9 * flat_mean, "a plain plane is even");

    // Panel lines: dark grooves (a quarter of the colour is left on the line).
    let (_, low, lines) = run(hull(|h| {
        h.plates = 1.0;
        h.line_width = 0.25;
    }));
    assert!(low < 0.5 * flat_mean, "darkest {low} against {flat_mean}");
    assert_ne!(flat, lines);

    // Dirt darkens the average, wear exposes bare, grey metal.
    let (dirty, ..) = run(hull(|h| {
        h.plates = 1.0;
        h.dirt = 1.0;
    }));
    assert!(
        dirty < 0.85 * flat_mean,
        "dirty {dirty} against {flat_mean}"
    );
    let (_, _, worn) = run(hull(|h| h.wear = 1.0));
    assert_ne!(flat, worn);

    // The same seed gives the same plates, another seed other ones.
    let seeded = |seed| {
        run(hull(|h| {
            h.plates = 1.0;
            h.variation = 1.0;
            h.seed = seed;
        }))
        .2
    };
    assert_eq!(seeded(3), seeded(3));
    assert_ne!(seeded(3), seeded(4));
}

/// A coated, plated ball and a window tower: the layers together.
#[test]
#[ignore = "writes a picture; run by hand with SPACE3D_PT_DUMP=dir"]
fn demo_layers() {
    let Some(gpu) = device() else { return };
    let paint = PtMaterial {
        base_color: [0.65, 0.07, 0.05],
        roughness: 0.55,
        clearcoat: 1.0,
        clearcoat_roughness: 0.04,
        ..PtMaterial::DEFAULT
    };
    let armour = hull(|h| {
        h.plates = 1.0;
        h.plate_size = 0.45;
        h.line_width = 0.05;
        h.variation = 0.6;
        h.wear = 0.45;
        h.dirt = 0.6;
        h.seed = 9;
    });
    let tower = PtMaterial {
        base_color: [0.3, 0.32, 0.38],
        emission: [3.0, 2.2, 1.2],
        emission_map: PtEmissionMap {
            pattern: 2,
            cell_size: 0.35,
            aspect: 0.8,
            fill: 0.55,
            lit: 0.6,
            variation: 0.5,
            seed: 2,
        },
        roughness: 0.5,
        ..PtMaterial::DEFAULT
    };
    let checker = PtMaterial {
        base_color: [0.5; 3],
        checker: true,
        uv_scale: 1.0,
        ..matte([0.5; 3])
    };
    let place = |x: f64, z: f64| DMat4::from_translation(DVec3::new(x, 0.0, z));
    let scene = PtScene {
        objects: vec![
            PtObject::new(
                plane(40.0),
                DMat4::from_translation(DVec3::new(0.0, -1.0, 0.0)),
                1,
            ),
            PtObject::new(sphere(1.0), place(-2.6, 0.0), 2),
            PtObject::new(sphere(1.0), place(0.0, 0.0), 3),
            PtObject::new(
                flat(space3d_mesh::primitives::cuboid(DVec3::new(1.6, 4.0, 1.6))),
                place(2.8, 0.0) * DMat4::from_translation(DVec3::new(0.0, 1.0, 0.0)),
                4,
            ),
        ],
        materials: vec![checker, paint, armour, tower],
        lights: vec![light(
            LightKind::Sun,
            DVec3::ZERO,
            DVec3::new(-0.5, -1.0, -0.6),
            |l| {
                l.intensity = 2.0;
                l.size = 2.0;
            },
        )],
        sky: [0.12, 0.15, 0.2],
        ..PtScene::default()
    };
    let camera = space3d_pathtracer::PtCamera::look_at(
        DVec3::new(0.5, 2.2, 9.0),
        DVec3::new(0.0, 0.5, 0.0),
        DVec3::Y,
        32f64.to_radians(),
    );
    let image = render(&gpu, &scene, &camera, &options(960, 540, 192));
    dump("layers", &image, 960);
}
