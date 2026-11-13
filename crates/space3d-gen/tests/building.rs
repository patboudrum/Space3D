//! The building generator (P3.6): four kinds, valid for every combination, deterministic,
//! labelled, with windows that hug the facades.

use glam::DVec3;
use space3d_gen::{Generated, ParamValue, Recipe, Surface};
use space3d_mesh::HalfEdgeMesh;

const KINDS: [&str; 4] = ["tower", "arch", "bridge", "blocks"];

fn building(kind: &str, seed: u64) -> Recipe {
    with(
        Recipe::new("building", seed).unwrap(),
        "kind",
        ParamValue::Choice(kind.into()),
    )
}

fn with(mut r: Recipe, id: &str, value: ParamValue) -> Recipe {
    r.params.set(id, value);
    r
}

fn float(r: Recipe, id: &str, v: f64) -> Recipe {
    with(r, id, ParamValue::Float(v))
}

/// No windows, bands or beacons: bare structure.
fn bare(kind: &str, seed: u64) -> Recipe {
    let r = float(float(building(kind, seed), "windows", 0.0), "bands", 0.0);
    with(r, "beacons", ParamValue::Bool(false))
}

fn count(g: &Generated, surface: Surface) -> usize {
    g.surfaces.iter().filter(|&&s| s == surface).count()
}

fn bits(mesh: &HalfEdgeMesh) -> (Vec<[u64; 3]>, Vec<Vec<u32>>) {
    let (positions, faces) = mesh.to_polygons();
    (
        positions
            .iter()
            .map(|p| p.to_array().map(f64::to_bits))
            .collect(),
        faces,
    )
}

/// Largest distance from a vertex to the nearest vertex of the mesh mirrored left/right.
fn asymmetry(mesh: &HalfEdgeMesh) -> f64 {
    let (positions, _) = mesh.to_polygons();
    positions
        .iter()
        .map(|p| {
            let mirrored = DVec3::new(-p.x, p.y, p.z);
            positions
                .iter()
                .map(|q| q.distance(mirrored))
                .fold(f64::INFINITY, f64::min)
        })
        .fold(0.0, f64::max)
}

#[test]
fn the_default_tower_stands_on_the_ground_up_to_its_height() {
    let g = Recipe::new("building", 0)
        .unwrap()
        .generate_surfaces()
        .unwrap();
    assert!(g.mesh.signed_volume() > 0.0);
    let (lo, hi) = g.mesh.bounds().unwrap();
    assert!(lo.y.abs() < 1e-9, "ground at y = 0, got {}", lo.y);
    assert!(hi.y >= 30.0 && hi.y < 31.0, "height {}", hi.y);
    assert_eq!(g.surfaces.len(), g.mesh.face_count());
}

#[test]
fn every_kind_is_valid_labelled_and_deterministic_over_many_seeds() {
    for kind in KINDS {
        for seed in 0..25 {
            let r = building(kind, seed);
            let g = r.generate_surfaces().unwrap();
            assert!(g.mesh.signed_volume() > 0.0, "{kind} seed {seed}");
            assert_eq!(g.surfaces.len(), g.mesh.face_count());
            assert_eq!(bits(&g.mesh), bits(&r.generate().unwrap()), "{kind} {seed}");
        }
    }
}

#[test]
fn every_combination_of_extreme_parameters_is_valid() {
    for kind in KINDS {
        for (width, height) in [(4.0, 6.0), (10.0, 30.0), (40.0, 120.0)] {
            for modules in [1, 8] {
                for flags in 0..32u32 {
                    let bit = |b: u32| f64::from((flags >> b) & 1);
                    let r = float(building(kind, u64::from(flags)), "width", width);
                    let r = float(r, "height", height);
                    let r = with(r, "modules", ParamValue::Int(modules));
                    let r = float(r, "taper", bit(0) * 0.5);
                    let r = float(r, "irregularity", bit(1));
                    let r = float(r, "bands", bit(2));
                    let r = float(r, "windows", bit(3));
                    let r = with(r, "beacons", ParamValue::Bool(bit(4) > 0.0));
                    let g = r.generate_surfaces().unwrap_or_else(|e| {
                        panic!("{kind} {width}x{height} m{modules} f{flags}: {e}")
                    });
                    assert!(
                        g.mesh.signed_volume() > 0.0,
                        "{kind} {width}x{height} m{modules} f{flags}"
                    );
                }
            }
        }
    }
}

#[test]
fn the_four_kinds_are_four_different_shapes() {
    let sizes: Vec<_> = KINDS
        .iter()
        .map(|k| {
            let (lo, hi) = bare(k, 3).generate().unwrap().bounds().unwrap();
            let d = hi - lo;
            [d.x, d.y, d.z].map(|v| (v * 1000.0).round() as i64)
        })
        .collect();
    for i in 0..sizes.len() {
        for j in 0..i {
            assert_ne!(
                sizes[i], sizes[j],
                "{} and {} look alike",
                KINDS[i], KINDS[j]
            );
        }
    }
}

#[test]
fn seeds_give_different_buildings() {
    for kind in KINDS {
        let shapes: std::collections::BTreeSet<_> = (0..20)
            .map(|s| bits(&building(kind, s).generate().unwrap()))
            .collect();
        assert!(shapes.len() >= 18, "{kind}: only {} distinct", shapes.len());
    }
}

#[test]
fn modules_repeat_the_unit() {
    let extent = |kind: &str, modules: i64| {
        let r = with(bare(kind, 1), "modules", ParamValue::Int(modules));
        let (lo, hi) = r.generate().unwrap().bounds().unwrap();
        hi - lo
    };
    for kind in ["arch", "bridge", "blocks"] {
        assert!(
            extent(kind, 4).x > extent(kind, 1).x * 2.0,
            "{kind} grows along X"
        );
    }
    assert!(extent("blocks", 4).z > extent("blocks", 1).z * 2.0);
    // A tower keeps its height whatever its tier count, but more tiers mean more faces.
    let faces = |m| {
        let r = with(bare("tower", 1), "modules", ParamValue::Int(m));
        r.generate().unwrap().face_count()
    };
    assert!(faces(8) > faces(2));
    assert!((extent("tower", 8).y - extent("tower", 2).y).abs() < 1e-9);
}

#[test]
fn heights_follow_the_height_parameter() {
    for kind in KINDS {
        for height in [20.0, 60.0] {
            let r = float(float(bare(kind, 5), "height", height), "irregularity", 0.0);
            let (lo, hi) = r.generate().unwrap().bounds().unwrap();
            assert!(lo.y.abs() < 1e-9, "{kind}");
            assert!((hi.y - height).abs() < 1e-6, "{kind}: {} vs {height}", hi.y);
        }
    }
}

#[test]
fn windows_bands_and_beacons_switch_on_and_off() {
    for kind in KINDS {
        let off = bare(kind, 2).generate_surfaces().unwrap();
        for s in [Surface::Window, Surface::Trim, Surface::Beacon] {
            assert_eq!(count(&off, s), 0, "{kind}: no {s:?} when switched off");
        }
        let lit = float(bare(kind, 2), "windows", 1.0)
            .generate_surfaces()
            .unwrap();
        assert!(count(&lit, Surface::Window) > 0, "{kind}: windows");
        let trimmed = float(bare(kind, 2), "bands", 1.0)
            .generate_surfaces()
            .unwrap();
        assert!(count(&trimmed, Surface::Trim) > 0, "{kind}: bands");
        let beacons = with(bare(kind, 2), "beacons", ParamValue::Bool(true))
            .generate_surfaces()
            .unwrap();
        assert!(count(&beacons, Surface::Beacon) > 0, "{kind}: beacons");
        // More light = more windows.
        let dim = float(bare(kind, 2), "windows", 0.2)
            .generate_surfaces()
            .unwrap();
        assert!(
            count(&lit, Surface::Window) > count(&dim, Surface::Window),
            "{kind}"
        );
    }
}

#[test]
fn the_window_count_stays_bounded_on_the_largest_buildings() {
    for kind in KINDS {
        let r = float(float(building(kind, 9), "windows", 1.0), "width", 40.0);
        let r = with(float(r, "height", 120.0), "modules", ParamValue::Int(8));
        let g = r.generate_surfaces().unwrap();
        // 6 faces per window box, 2400 windows at most (and a little slack for rounding).
        assert!(count(&g, Surface::Window) <= 6 * 2400 + 24, "{kind}");
    }
}

#[test]
fn tower_windows_hug_the_facades() {
    // Straight tower, square tiers: every window vertex lies on the wall, within the sunk and
    // raised depth of the box.
    let r = float(
        float(building("tower", 4), "taper", 0.0),
        "irregularity",
        0.0,
    );
    let r = float(float(r, "windows", 1.0), "bands", 0.0);
    let g = r.generate_surfaces().unwrap();
    let (positions, faces) = g.mesh.to_polygons();
    let mut seen = 0;
    for (face, _) in faces
        .iter()
        .zip(&g.surfaces)
        .filter(|&(_, &s)| s == Surface::Window)
    {
        for &i in face {
            let p = positions[i as usize];
            let reach = p.x.abs().max(p.z.abs());
            assert!((4.9..=5.11).contains(&reach), "vertex off the wall: {p:?}");
            seen += 1;
        }
    }
    assert!(seen > 0);
}

#[test]
fn the_arcade_is_symmetric_left_to_right() {
    for modules in [1, 2, 5] {
        let r = with(bare("arch", 6), "modules", ParamValue::Int(modules));
        assert!(asymmetry(&r.generate().unwrap()) < 1e-9, "{modules} arches");
    }
}

#[test]
fn building_rerolls_stay_valid_and_keep_locks() {
    let mut r = building("bridge", 11);
    r.locked.insert("kind".into());
    for _ in 0..60 {
        r = r.reroll().unwrap();
        assert_eq!(
            r.params.get("kind"),
            Some(&ParamValue::Choice("bridge".into()))
        );
        assert!(r.generate().unwrap().signed_volume() > 0.0);
    }
}
