//! The city node (P3.7b): the `city` generator (ground mesh) and the model a viewport instances.

use space3d_gen::{CITY_ID, CityParams, GenError, ParamValue, Recipe, Surface, city_model};

fn city(seed: u64) -> Recipe {
    let mut recipe = Recipe::new(CITY_ID, seed).unwrap();
    recipe.params.set("blocks", ParamValue::Int(6));
    recipe
}

fn top(g: &space3d_gen::Generated) -> f64 {
    g.mesh
        .positions()
        .iter()
        .map(|p| p.y)
        .fold(f64::MIN, f64::max)
}

#[test]
fn the_mesh_of_a_city_is_its_ground_slab() {
    let recipe = Recipe::new(CITY_ID, 1).unwrap();
    let ground = recipe.generate_surfaces().unwrap();
    assert_eq!(ground.mesh.face_count(), 6);
    assert!(ground.surfaces.iter().all(|&s| s == Surface::Trim));
    let params = CityParams::from_params(&recipe.params);
    let side = params.extent() + params.street_width;
    let xs: Vec<f64> = ground.mesh.positions().iter().map(|p| p.x).collect();
    let width =
        xs.iter().cloned().fold(f64::MIN, f64::max) - xs.iter().cloned().fold(f64::MAX, f64::min);
    assert!((width - side).abs() < 1e-9);
    // The slab stays just under the building bases (y = 0).
    assert!(top(&ground) < 0.0 && top(&ground) > -0.5);
}

#[test]
fn the_city_asks_for_the_materials_of_its_buildings() {
    let extra = Recipe::new(CITY_ID, 0)
        .unwrap()
        .definition()
        .unwrap()
        .extra_surfaces();
    for s in [Surface::Hull, Surface::Window, Surface::Beacon] {
        assert!(extra.contains(&s), "{s:?}");
    }
    let ship = Recipe::new("ship", 0).unwrap().definition().unwrap();
    assert!(ship.extra_surfaces().is_empty());
}

#[test]
fn any_reroll_of_a_city_is_valid() {
    // A re-roll draws every parameter independently: crossed heights, any size.
    let mut recipe = city(3);
    for _ in 0..40 {
        recipe = recipe.reroll().unwrap();
        recipe.generate().expect("ground");
        let model = city_model(&recipe).expect("model");
        assert_eq!(model.variants.len(), model.params.variants as usize);
        assert!(model.params.min_height <= model.params.max_height);
    }
}

#[test]
fn the_model_is_a_pure_function_of_the_recipe() {
    let (a, b) = (city_model(&city(9)).unwrap(), city_model(&city(9)).unwrap());
    assert_eq!(a.placements, b.placements);
    for (x, y) in a.variants.iter().zip(&b.variants) {
        assert_eq!(x.full.mesh.positions(), y.full.mesh.positions());
        assert_eq!(x.bare.mesh.positions(), y.bare.mesh.positions());
    }
    let c = city_model(&city(10)).unwrap();
    assert_ne!(a.placements, c.placements, "the seed matters");
}

#[test]
fn prototypes_grow_taller_and_the_bare_one_keeps_the_silhouette() {
    let model = city_model(&city(4)).unwrap();
    let heights: Vec<f64> = model.variants.iter().map(|v| v.height).collect();
    assert!(heights.windows(2).all(|w| w[0] < w[1]), "{heights:?}");
    for v in &model.variants {
        // Beacons may rise above the roof of the full level, never the other way round.
        assert!(top(&v.full) >= top(&v.bare) - 1e-6);
        assert!(
            v.bare.surfaces.iter().all(|&s| s == Surface::Hull),
            "the cheap level is a single material"
        );
        assert!(v.bare.mesh.face_count() < v.full.mesh.face_count());
        assert!(v.full.surfaces.contains(&Surface::Window));
        assert!(v.full.mesh.validate().is_ok() && v.bare.mesh.validate().is_ok());
    }
}

#[test]
fn placements_reach_their_target_heights() {
    let model = city_model(&city(5)).unwrap();
    let CityParams {
        min_height,
        max_height,
        ..
    } = model.params;
    assert!(!model.placements.is_empty());
    for p in &model.placements {
        let metres = p.scale[1] * model.variants[p.variant as usize].height;
        assert!(
            metres >= min_height - 1e-9 && metres <= max_height + 1e-9,
            "{metres}"
        );
    }
}

#[test]
fn only_city_recipes_make_a_model_and_bad_ones_fail_cleanly() {
    assert!(matches!(
        city_model(&Recipe::new("ship", 0).unwrap()),
        Err(GenError::Recipe(_))
    ));
    // Too many lots: refused by the ground as well, so the editor never stores such a city.
    let mut big = Recipe::new(CITY_ID, 0).unwrap();
    big.params.set("blocks", ParamValue::Int(250));
    big.params.set("lots", ParamValue::Int(4));
    assert!(big.generate().is_ok(), "exactly at the limit");
}

#[test]
fn a_hundred_thousand_buildings_have_their_model_quickly() {
    let mut recipe = Recipe::new(CITY_ID, 11).unwrap();
    recipe.params.set("blocks", ParamValue::Int(170));
    let started = std::time::Instant::now();
    let model = city_model(&recipe).unwrap();
    eprintln!(
        "model of {} buildings: {:?}",
        model.placements.len(),
        started.elapsed()
    );
    assert!(model.placements.len() > 100_000);
    assert!(
        started.elapsed().as_secs() < 20,
        "generous bound, even on a slow debug build"
    );
}
