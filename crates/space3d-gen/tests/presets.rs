//! Ship style presets (P3.5): valid, complete, distinct, and respectful of seed and locks.

use space3d_gen::{GenError, ParamValue, Recipe, find, presets, presets_for};

fn ship(seed: u64) -> Recipe {
    Recipe::new("ship", seed).unwrap()
}

fn bits(recipe: &Recipe) -> (Vec<[u64; 3]>, Vec<Vec<u32>>) {
    let (positions, faces) = recipe.generate().unwrap().to_polygons();
    (
        positions
            .iter()
            .map(|p| p.to_array().map(f64::to_bits))
            .collect(),
        faces,
    )
}

/// Largest distance from a vertex to the nearest vertex of the mirrored mesh.
fn asymmetry(recipe: &Recipe) -> f64 {
    let (positions, _) = recipe.generate().unwrap().to_polygons();
    positions
        .iter()
        .map(|o| {
            positions
                .iter()
                .map(|m| ((o.x + m.x).powi(2) + (o.y - m.y).powi(2) + (o.z - m.z).powi(2)).sqrt())
                .fold(f64::INFINITY, f64::min)
        })
        .fold(0.0, f64::max)
}

fn ids() -> Vec<&'static str> {
    presets_for("ship").map(|p| p.id).collect()
}

#[test]
fn the_ship_has_four_presets_and_the_pylon_none() {
    assert_eq!(ids(), ["military", "cargo", "sleek", "alien"]);
    assert_eq!(presets_for("pylon").count(), 0);
    assert_eq!(presets().len(), 4);
}

#[test]
fn every_preset_names_every_parameter_once_with_valid_values() {
    let schema = find("ship").unwrap().schema();
    for preset in presets_for("ship") {
        let set: Vec<_> = preset.values().map(|(id, _)| id).collect();
        for def in schema {
            assert_eq!(
                set.iter().filter(|i| **i == def.id).count(),
                1,
                "{} / {}",
                preset.id,
                def.id
            );
            let (_, value) = preset.values().find(|(i, _)| *i == def.id).unwrap();
            def.check(&value)
                .unwrap_or_else(|e| panic!("{}: {e}", preset.id));
        }
        assert_eq!(set.len(), schema.len(), "{}", preset.id);
    }
}

#[test]
fn applying_a_preset_gives_a_valid_symmetric_ship_for_many_seeds() {
    for id in ids() {
        for seed in 0..25 {
            let recipe = ship(seed).with_preset(id).unwrap();
            assert!(recipe.generate().is_ok(), "{id} seed {seed}");
            assert!(asymmetry(&recipe) < 1e-9, "{id} seed {seed}");
        }
    }
}

#[test]
fn a_preset_is_independent_of_the_previous_parameters_and_keeps_the_seed() {
    for id in ids() {
        let from_default = ship(9).with_preset(id).unwrap();
        let from_rerolled = ship(9).reroll().unwrap().with_preset(id).unwrap();
        assert_eq!(from_default.params, from_rerolled.params, "{id}");
        assert_eq!(from_rerolled.seed, ship(9).reroll().unwrap().seed);
        // Applying twice changes nothing.
        assert_eq!(from_default.with_preset(id).unwrap(), from_default);
    }
}

#[test]
fn the_four_presets_are_four_different_ships() {
    let shapes: Vec<_> = ids()
        .into_iter()
        .map(|id| bits(&ship(3).with_preset(id).unwrap()))
        .collect();
    for (i, a) in shapes.iter().enumerate() {
        for b in &shapes[i + 1..] {
            assert_ne!(a, b);
        }
    }
    // And each has the silhouette that defines it.
    let hull = |id: &str| match ship(3).with_preset(id).unwrap().params.get("hull") {
        Some(ParamValue::Choice(h)) => h.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        ids().iter().map(|i| hull(i)).collect::<Vec<_>>(),
        ["wedge", "brick", "cigar", "hammer"]
    );
}

#[test]
fn the_styles_differ_in_the_way_their_name_promises() {
    let len = |id: &str| ship(3).with_preset(id).unwrap().params.float("length");
    let panels = |id: &str| ship(3).with_preset(id).unwrap().params.float("panels");
    let windows = |id: &str| ship(3).with_preset(id).unwrap().params.float("windows");
    assert!(len("cargo") > len("military") && len("cargo") > len("sleek"));
    assert!(panels("military") > panels("sleek") && panels("alien") == 0.0);
    assert!(windows("sleek") > windows("military") && windows("alien") == 0.0);
}

#[test]
fn locked_parameters_survive_a_preset() {
    let mut recipe = ship(5);
    recipe.params.set("length", ParamValue::Float(33.0));
    recipe.locked.insert("length".into());
    let styled = recipe.with_preset("military").unwrap();
    assert_eq!(styled.params.float("length"), 33.0);
    assert_eq!(styled.params.choice("hull"), "wedge");
    assert!(styled.locked.contains("length"));
}

#[test]
fn an_unknown_preset_or_a_generator_without_presets_is_refused() {
    assert!(matches!(
        ship(1).with_preset("pirate"),
        Err(GenError::Recipe(_))
    ));
    let pylon = Recipe::new("pylon", 1).unwrap();
    assert!(matches!(
        pylon.with_preset("military"),
        Err(GenError::Recipe(_))
    ));
}

#[test]
fn presets_are_deterministic() {
    for id in ids() {
        assert_eq!(
            bits(&ship(11).with_preset(id).unwrap()),
            bits(&ship(11).with_preset(id).unwrap())
        );
    }
}
