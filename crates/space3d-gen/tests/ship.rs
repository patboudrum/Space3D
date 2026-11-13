//! The ship generator (P3.3): valid, deterministic, varied and symmetric left/right.

use space3d_gen::{ParamKind, ParamValue, Recipe, find};
use space3d_mesh::HalfEdgeMesh;

fn ship(seed: u64) -> Recipe {
    Recipe::new("ship", seed).unwrap()
}

fn with(mut recipe: Recipe, id: &str, value: ParamValue) -> Recipe {
    recipe.params.set(id, value);
    recipe
}

fn choice(recipe: Recipe, id: &str, option: &str) -> Recipe {
    with(recipe, id, ParamValue::Choice(option.into()))
}

fn options(id: &str) -> &'static [&'static str] {
    let def = find("ship")
        .unwrap()
        .schema()
        .iter()
        .find(|p| p.id == id)
        .unwrap();
    match def.kind {
        ParamKind::Choice { options, .. } => options,
        _ => panic!("{id} is not a choice"),
    }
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

/// Largest distance from a vertex to the nearest vertex of the mirrored mesh.
fn asymmetry(mesh: &HalfEdgeMesh) -> f64 {
    let (positions, _) = mesh.to_polygons();
    let mut mirrored: Vec<[f64; 3]> = positions.iter().map(|p| [-p.x, p.y, p.z]).collect();
    let mut original: Vec<[f64; 3]> = positions.iter().map(|p| p.to_array()).collect();
    let key = |a: &[f64; 3], b: &[f64; 3]| a.partial_cmp(b).unwrap();
    // Sorting after rounding would be fragile; match each vertex to its nearest partner instead.
    mirrored.sort_by(key);
    original.sort_by(key);
    original
        .iter()
        .map(|o| {
            mirrored
                .iter()
                .map(|m| {
                    ((o[0] - m[0]).powi(2) + (o[1] - m[1]).powi(2) + (o[2] - m[2]).powi(2)).sqrt()
                })
                .fold(f64::INFINITY, f64::min)
        })
        .fold(0.0, f64::max)
}

#[test]
fn the_ship_is_registered_and_the_default_is_valid() {
    let mesh = ship(0).generate().unwrap();
    assert!(mesh.signed_volume() > 0.0);
    let (lo, hi) = mesh.bounds().unwrap();
    // Longer than wide, nose and tail along Z, centred on the length.
    assert!(hi.z - lo.z > hi.x - lo.x);
    assert!(lo.z < 0.0 && hi.z > 0.0);
}

#[test]
fn the_same_seed_gives_the_same_ship_bit_for_bit() {
    for seed in [0, 1, 42, u64::MAX] {
        assert_eq!(
            bits(&ship(seed).generate().unwrap()),
            bits(&ship(seed).generate().unwrap())
        );
    }
}

#[test]
fn different_seeds_give_different_ships() {
    let shapes: std::collections::BTreeSet<_> = (0..40)
        .map(|s| bits(&ship(s).generate().unwrap()).0)
        .collect();
    assert_eq!(shapes.len(), 40);
}

#[test]
fn every_hull_wing_and_engine_combination_is_a_valid_symmetric_ship() {
    for hull in options("hull") {
        for wings in options("wings") {
            for engines in 1..=6 {
                let recipe = with(
                    choice(choice(ship(7), "hull", hull), "wings", wings),
                    "engines",
                    ParamValue::Int(engines),
                );
                let mesh = recipe
                    .generate()
                    .unwrap_or_else(|e| panic!("{hull}/{wings}/{engines}: {e}"));
                assert!(mesh.signed_volume() > 0.0, "{hull}/{wings}/{engines}");
                assert!(asymmetry(&mesh) < 1e-9, "{hull}/{wings}/{engines}");
            }
        }
    }
}

#[test]
fn random_ships_are_valid_and_symmetric() {
    // Re-roll draws every parameter over its whole range: extremes included.
    let mut recipe = ship(1);
    for _ in 0..150 {
        recipe = recipe.reroll().unwrap();
        let mesh = recipe
            .generate()
            .unwrap_or_else(|e| panic!("{recipe:?}: {e}"));
        assert!(mesh.signed_volume() > 0.0, "{recipe:?}");
        assert!(asymmetry(&mesh) < 1e-9, "{recipe:?}");
    }
}

#[test]
fn the_hull_families_have_different_silhouettes() {
    let boxes: Vec<_> = options("hull")
        .iter()
        .map(|h| {
            let mesh = choice(ship(3), "hull", h).generate().unwrap();
            let (lo, hi) = mesh.bounds().unwrap();
            (hi - lo, bits(&mesh).0)
        })
        .collect();
    for (i, a) in boxes.iter().enumerate() {
        for b in &boxes[i + 1..] {
            assert_ne!(a.1, b.1);
        }
    }
}

#[test]
fn wings_widen_the_ship_and_none_means_no_wings() {
    let width = |wings: &str, span: f64| {
        let recipe = with(
            choice(ship(5), "wings", wings),
            "wing_span",
            ParamValue::Float(span),
        );
        let (lo, hi) = recipe.generate().unwrap().bounds().unwrap();
        hi.x - lo.x
    };
    assert!(width("swept", 1.0) > width("none", 1.0));
    assert!(width("swept", 1.0) > width("swept", 0.2));
    assert_eq!(width("none", 0.2), width("none", 1.0));
}

#[test]
fn engines_and_bridge_change_the_mesh() {
    let faces = |r: Recipe| r.generate().unwrap().face_count();
    let base = ship(2);
    assert!(
        faces(with(base.clone(), "engines", ParamValue::Int(4)))
            > faces(with(base.clone(), "engines", ParamValue::Int(1)))
    );
    assert!(faces(base.clone()) > faces(with(base, "bridge", ParamValue::Bool(false))));
}

#[test]
fn a_section_does_not_depend_on_the_section_count() {
    let a = bits(
        &with(ship(9), "sections", ParamValue::Int(5))
            .generate()
            .unwrap(),
    )
    .0;
    let b = bits(
        &with(ship(9), "sections", ParamValue::Int(6))
            .generate()
            .unwrap(),
    )
    .0;
    // The first 8 vertices are the tail ring: same envelope position, same sub-stream.
    assert_eq!(a[..8], b[..8]);
}
