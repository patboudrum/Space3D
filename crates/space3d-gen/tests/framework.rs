//! The generator framework: determinism by seed, parameter validation, re-roll and locks.

use space3d_gen::{GenError, ParamError, ParamKind, ParamValue, Params, Recipe, find, generators};
use space3d_mesh::HalfEdgeMesh;

fn pylon(seed: u64) -> Recipe {
    Recipe::new("pylon", seed).unwrap()
}

fn polygons(mesh: &HalfEdgeMesh) -> (Vec<[u64; 3]>, Vec<Vec<u32>>) {
    let (positions, faces) = mesh.to_polygons();
    let bits = positions
        .iter()
        .map(|p| p.to_array().map(f64::to_bits))
        .collect();
    (bits, faces)
}

#[test]
fn the_same_seed_and_parameters_give_the_same_mesh_bit_for_bit() {
    for seed in [0, 1, 42, u64::MAX] {
        let a = polygons(&pylon(seed).generate().unwrap());
        let b = polygons(&pylon(seed).generate().unwrap());
        assert_eq!(a, b, "seed {seed}");
    }
}

#[test]
fn different_seeds_give_different_shapes() {
    let shapes: std::collections::BTreeSet<_> = (0..40)
        .map(|seed| polygons(&pylon(seed).generate().unwrap()).0)
        .collect();
    assert_eq!(shapes.len(), 40);
}

#[test]
fn a_parameter_change_changes_the_mesh() {
    let base = pylon(5);
    let mut taller = base.clone();
    taller.params.set("tiers", ParamValue::Int(6));
    assert_ne!(
        polygons(&base.generate().unwrap()),
        polygons(&taller.generate().unwrap())
    );
}

#[test]
fn a_tier_does_not_depend_on_how_many_tiers_follow_it() {
    // One random sub-stream per tier: adding tiers must not reshuffle the existing ones.
    let (mut three, mut four) = (pylon(9), pylon(9));
    three.params.set("tiers", ParamValue::Int(3));
    four.params.set("tiers", ParamValue::Int(4));
    let a = polygons(&three.generate().unwrap()).0;
    let b = polygons(&four.generate().unwrap()).0;
    // Tier 0 = a body (8 vertices) and four fins (4 * 8), the very first things pushed.
    assert_eq!(a[..40], b[..40]);
    assert_ne!(a, b);
}

#[test]
fn the_default_pylon_of_seed_42_has_a_pinned_shape() {
    let mesh = pylon(42).generate().unwrap();
    let (min, max) = mesh.bounds().unwrap();
    // Positions go through sin/cos (cylinders): compare with a tolerance, not bit for bit.
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert_eq!(
        (mesh.vertex_count(), mesh.face_count()),
        PINNED_COUNTS,
        "bounds {min:?} {max:?}"
    );
    assert!(near(min.y, 0.0), "{min:?}");
    assert!(near(max.y, PINNED_TOP), "{max:?}");
}

const PINNED_COUNTS: (usize, usize) = (209, 159);
const PINNED_TOP: f64 = 9.585532331077642;

#[test]
fn every_seed_gives_a_valid_closed_mesh_with_volume() {
    for seed in 0..300 {
        let mesh = pylon(seed)
            .generate()
            .unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        mesh.validate().unwrap();
        assert!(mesh.signed_volume() > 0.0, "seed {seed}");
    }
}

#[test]
fn the_extremes_of_every_parameter_generate() {
    let def = find("pylon").unwrap();
    for pick_max in [false, true] {
        let mut recipe = pylon(1);
        for p in def.schema() {
            let value = match p.kind {
                ParamKind::Float { min, max, .. } => {
                    ParamValue::Float(if pick_max { max } else { min })
                }
                ParamKind::Int { min, max, .. } => {
                    ParamValue::Int(if pick_max { max } else { min })
                }
                ParamKind::Bool { .. } => ParamValue::Bool(pick_max),
                ParamKind::Choice { options, .. } => {
                    ParamValue::Choice(options[if pick_max { options.len() - 1 } else { 0 }].into())
                }
            };
            recipe.params.set(p.id, value);
        }
        recipe.generate().unwrap();
    }
}

#[test]
fn every_schema_is_well_formed() {
    assert!(!generators().is_empty());
    for g in generators() {
        let mut ids = std::collections::BTreeSet::new();
        for p in g.schema() {
            assert!(ids.insert(p.id), "{}: duplicate `{}`", g.id(), p.id);
            assert!(p.id.chars().all(|c| c.is_ascii_lowercase() || c == '_'));
            p.check(&p.default_value())
                .unwrap_or_else(|e| panic!("{}.{}: {e}", g.id(), p.id));
            match p.kind {
                ParamKind::Float { min, max, .. } => assert!(min < max),
                ParamKind::Int { min, max, .. } => assert!(min < max),
                ParamKind::Choice { options, default } => assert!(options.contains(&default)),
                ParamKind::Bool { .. } => {}
            }
        }
        assert!(Recipe::new(g.id(), 0).unwrap().generate().is_ok());
    }
}

#[test]
fn bad_parameters_are_refused_and_missing_ones_default() {
    let schema = find("pylon").unwrap().schema();
    let mut params = Params::default();
    let normalized = params.normalized(schema).unwrap();
    assert_eq!(normalized, Params::defaults(schema));

    params.set("nope", ParamValue::Bool(true));
    assert_eq!(
        params.normalized(schema),
        Err(ParamError::Unknown("nope".into()))
    );

    for (id, value) in [
        ("tiers", ParamValue::Float(3.0)),
        ("tiers", ParamValue::Int(0)),
        ("tiers", ParamValue::Int(13)),
        ("taper", ParamValue::Float(f64::NAN)),
        ("taper", ParamValue::Float(f64::INFINITY)),
        ("taper", ParamValue::Float(0.5)),
        ("fins", ParamValue::Int(1)),
    ] {
        let mut p = Params::default();
        p.set(id, value.clone());
        assert!(p.normalized(schema).is_err(), "{id} = {value:?}");
    }
    let mut p = Params::default();
    p.set("shape", ParamValue::Choice("hexagon".into()));
    assert!(matches!(
        p.normalized(schema),
        Err(ParamError::UnknownOption { .. })
    ));
}

#[test]
fn a_bad_recipe_is_an_error_not_a_panic() {
    assert!(matches!(
        Recipe::new("nope", 0),
        Err(GenError::UnknownGenerator(_))
    ));
    let mut r = pylon(0);
    r.generator = "nope".into();
    assert!(matches!(r.generate(), Err(GenError::UnknownGenerator(_))));
    let mut r = pylon(0);
    r.params.set("tiers", ParamValue::Int(99));
    assert!(matches!(r.generate(), Err(GenError::Params(_))));
    let mut r = pylon(0);
    r.locked.insert("nope".into());
    assert!(matches!(r.generate(), Err(GenError::Recipe(_))));
}

#[test]
fn reroll_is_deterministic_and_changes_seed_and_parameters() {
    let a = pylon(7);
    let (b, c) = (a.reroll().unwrap(), a.reroll().unwrap());
    assert_eq!(b, c);
    assert_ne!(b.seed, a.seed);
    assert_ne!(b.params, a.params);
    // The next re-roll continues the sequence rather than repeating.
    assert_ne!(b.reroll().unwrap().seed, b.seed);
    assert_ne!(b.reroll().unwrap(), a);
}

#[test]
fn locked_parameters_survive_a_reroll() {
    let mut r = pylon(3);
    r.params.set("tiers", ParamValue::Int(8));
    r.locked.insert("tiers".into());
    r.locked.insert("shape".into());
    for _ in 0..50 {
        r = r.reroll().unwrap();
        assert_eq!(r.params.int("tiers"), 8);
        assert_eq!(r.params.choice("shape"), "box");
        r.generate().unwrap();
    }
}

#[test]
fn a_locked_seed_stays_and_the_parameters_still_move() {
    let mut r = pylon(11);
    r.seed_locked = true;
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..20 {
        r = r.reroll().unwrap();
        assert_eq!(r.seed, 11);
        seen.insert(format!("{:?}", r.params));
    }
    assert!(seen.len() > 10, "re-roll with a locked seed got stuck");
}

#[test]
fn locking_one_parameter_does_not_change_what_the_others_become() {
    let free = pylon(21).reroll().unwrap();
    let mut locked = pylon(21);
    locked.locked.insert("twist".into());
    let locked = locked.reroll().unwrap();
    assert_eq!(locked.seed, free.seed);
    for (id, value) in free.params.iter() {
        if id == "twist" {
            assert_eq!(locked.params.float("twist"), 0.0);
        } else {
            assert_eq!(locked.params.get(id), Some(value), "{id}");
        }
    }
}

#[test]
fn a_recipe_survives_a_json_round_trip_exactly() {
    let mut r = pylon(u64::MAX - 3).reroll().unwrap();
    r.locked.insert("taper".into());
    r.seed_locked = true;
    let text = serde_json::to_string(&r).unwrap();
    let back: Recipe = serde_json::from_str(&text).unwrap();
    assert_eq!(back, r);
    assert_eq!(
        polygons(&back.generate().unwrap()),
        polygons(&r.generate().unwrap())
    );
    // Optional fields are optional.
    let minimal: Recipe =
        serde_json::from_str(r#"{"generator":"pylon","seed":1,"params":{"tiers":{"int":2}}}"#)
            .unwrap();
    assert!(minimal.locked.is_empty() && !minimal.seed_locked);
    assert_eq!(minimal.validated().unwrap().params.int("tiers"), 2);
}
