//! The ship's modular structure (E10.5b): collars, hatches, landing legs and side pods are
//! optional, deterministic, symmetric and follow the hull.

use space3d_gen::{ParamValue, Recipe};
use space3d_mesh::HalfEdgeMesh;

fn ship(seed: u64) -> Recipe {
    Recipe::new("ship", seed)
        .unwrap()
        .with_preset("cargo")
        .unwrap()
}

fn with(mut recipe: Recipe, id: &str, value: ParamValue) -> Recipe {
    recipe.params.set(id, value);
    recipe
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

fn faces(recipe: &Recipe) -> usize {
    recipe.generate().unwrap().face_count()
}

/// Largest distance from a vertex to the nearest vertex of the mirror image of the mesh.
fn asymmetry(mesh: &HalfEdgeMesh) -> f64 {
    let (positions, _) = mesh.to_polygons();
    positions
        .iter()
        .map(|p| {
            positions
                .iter()
                .map(|q| ((p.x + q.x).powi(2) + (p.y - q.y).powi(2) + (p.z - q.z).powi(2)).sqrt())
                .fold(f64::INFINITY, f64::min)
        })
        .fold(0.0, f64::max)
}

#[test]
fn a_ship_without_them_is_exactly_what_it_was() {
    // The four parameters default to nothing: explicit zeros change not a bit.
    let plain = ship(5).generate().unwrap();
    let zeros = [
        ("modules", ParamValue::Int(0)),
        ("greebles", ParamValue::Float(0.0)),
        ("legs", ParamValue::Int(0)),
        ("pods", ParamValue::Int(0)),
    ]
    .into_iter()
    .fold(ship(5), |r, (id, v)| with(r, id, v));
    assert_eq!(bits(&plain), bits(&zeros.generate().unwrap()));
}

#[test]
fn each_feature_adds_geometry_and_scales_with_its_count() {
    let base = faces(&ship(5));
    for (id, low, high) in [
        ("modules", ParamValue::Int(2), ParamValue::Int(6)),
        ("greebles", ParamValue::Float(0.3), ParamValue::Float(1.0)),
        ("legs", ParamValue::Int(1), ParamValue::Int(4)),
        ("pods", ParamValue::Int(1), ParamValue::Int(2)),
    ] {
        let (a, b) = (
            faces(&with(ship(5), id, low)),
            faces(&with(ship(5), id, high)),
        );
        assert!(a > base && b > a, "{id}: {base} < {a} < {b}");
    }
}

#[test]
fn the_landing_legs_are_the_lowest_part_and_stand_apart() {
    let flat = ship(5).generate().unwrap();
    let legged = with(ship(5), "legs", ParamValue::Int(3))
        .generate()
        .unwrap();
    let ((lo_flat, _), (lo, hi)) = (flat.bounds().unwrap(), legged.bounds().unwrap());
    assert!(
        lo.y < lo_flat.y - 0.5,
        "legs reach below the hull: {lo:?} vs {lo_flat:?}"
    );
    // The feet are inside the hull's footprint: legs do not stretch the ship sideways or along.
    let (flat_lo, flat_hi) = flat.bounds().unwrap();
    assert!(hi.z <= flat_hi.z + 1e-9 && lo.z >= flat_lo.z - 1e-9);
}

#[test]
fn everything_is_deterministic_and_left_right_symmetric() {
    let full = |seed| {
        [
            ("modules", ParamValue::Int(6)),
            ("greebles", ParamValue::Float(1.0)),
            ("legs", ParamValue::Int(4)),
            ("pods", ParamValue::Int(2)),
        ]
        .into_iter()
        .fold(ship(seed), |r, (id, v)| with(r, id, v))
    };
    for seed in [1, 2, 3, 4] {
        let mesh = full(seed).generate().unwrap();
        assert_eq!(bits(&mesh), bits(&full(seed).generate().unwrap()), "{seed}");
        assert!(mesh.signed_volume() > 0.0, "{seed}");
        assert!(asymmetry(&mesh) < 1e-9, "{seed}");
    }
    assert_ne!(
        bits(&full(1).generate().unwrap()),
        bits(&full(2).generate().unwrap()),
        "another seed, other hatches"
    );
}
