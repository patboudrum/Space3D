//! The `asteroids` generator and its model (P4.5).

use space3d_gen::{
    ASTEROIDS_ID, GenError, ParamValue, ROCK_DETAILS, Recipe, asteroid_model, field_params, find,
};
use space3d_mesh::HalfEdgeMesh;

fn recipe(seed: u64, count: i64) -> Recipe {
    let mut r = Recipe::new(ASTEROIDS_ID, seed).unwrap();
    r.params.set("count", ParamValue::Int(count));
    r
}

fn radius(mesh: &HalfEdgeMesh) -> f64 {
    mesh.positions()
        .iter()
        .map(|p| p.length())
        .fold(0.0, f64::max)
}

#[test]
fn the_node_mesh_is_a_small_closed_marker() {
    let generated = recipe(3, 100).generate_surfaces().unwrap();
    assert!(generated.mesh.is_closed());
    assert!(
        generated.mesh.face_count() < 100,
        "a few bytes, whatever the field"
    );
    // As big as the smallest rocks.
    assert!(radius(&generated.mesh) < 2.0);
    assert!(find(ASTEROIDS_ID).is_some());
}

#[test]
fn the_model_has_every_variant_at_every_level_and_one_placement_per_rock() {
    let mut r = recipe(5, 3_000);
    r.params.set("variants", ParamValue::Int(4));
    let model = asteroid_model(&r).unwrap();
    assert_eq!(model.placements.len(), 3_000);
    assert_eq!(model.variants.len(), 4);
    for variant in &model.variants {
        assert_eq!(variant.levels.len(), ROCK_DETAILS.len());
        let faces: Vec<usize> = variant.levels.iter().map(|m| m.face_count()).collect();
        assert_eq!(faces, [1_280, 320, 80]);
        assert!(variant.levels.iter().all(|m| m.is_closed()));
        // The first level contains the others: it is the one that serves for culling.
        let first = radius(&variant.levels[0]);
        assert!(variant.levels.iter().all(|m| radius(m) <= first + 1e-9));
    }
    assert!(model.placements.iter().all(|p| p.variant < 4));
    let variants: std::collections::BTreeSet<Vec<u64>> = model
        .variants
        .iter()
        .map(|v| {
            v.levels[0]
                .positions()
                .iter()
                .map(|p| p.x.to_bits())
                .collect()
        })
        .collect();
    assert_eq!(variants.len(), 4, "the models differ");
}

#[test]
fn the_model_is_deterministic_by_seed() {
    let key = |seed| {
        let model = asteroid_model(&recipe(seed, 500)).unwrap();
        let rocks: Vec<[u64; 3]> = model
            .placements
            .iter()
            .map(|p| p.position.map(f64::to_bits))
            .collect();
        let shape: Vec<u64> = model.variants[0].levels[0]
            .positions()
            .iter()
            .map(|p| p.x.to_bits())
            .collect();
        (rocks, shape)
    };
    assert_eq!(key(1), key(1));
    assert_ne!(key(1).0, key(2).0);
    assert_ne!(key(1).1, key(2).1);
}

#[test]
fn sizes_given_in_either_order_are_sorted() {
    let mut r = recipe(1, 100);
    r.params.set("min_size", ParamValue::Float(9.0));
    r.params.set("max_size", ParamValue::Float(2.0));
    let params = field_params(&r.validated().unwrap().params);
    assert_eq!((params.min_size, params.max_size), (2.0, 9.0));
    assert!(
        asteroid_model(&r).is_ok(),
        "a re-roll may draw them this way"
    );
}

#[test]
fn other_recipes_and_bad_numbers_are_refused() {
    let city = Recipe::new("city", 0).unwrap();
    assert!(matches!(asteroid_model(&city), Err(GenError::Recipe(_))));
    let mut r = recipe(1, 100);
    r.params.set("count", ParamValue::Int(10_000_000));
    assert!(asteroid_model(&r).is_err());
    let mut r = recipe(1, 100);
    r.params.set("shape", ParamValue::Choice("ring".into()));
    assert!(asteroid_model(&r).is_err());
}

#[test]
fn re_rolling_keeps_a_valid_field() {
    let mut r = recipe(1, 200);
    for _ in 0..15 {
        r = r.reroll().unwrap();
        r.params.set("count", ParamValue::Int(200));
        asteroid_model(&r).unwrap();
    }
}
