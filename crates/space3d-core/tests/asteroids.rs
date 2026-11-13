//! Asteroid field nodes (P4.5): a generator node whose recipe the project file keeps unchanged
//! (format v10: no new field), with a demo project for the screenshot.

use glam::{DQuat, DVec3};
use space3d_core::{
    ASTEROIDS_ID, AddNode, History, NodeKind, ParamValue, PlanetKind, PlanetParams, PrimitiveKind,
    Recipe, Scene, Transform, generate_mesh, scene_from_json, scene_to_json,
};

fn add_field(scene: &mut Scene, history: &mut History, recipe: Recipe) -> space3d_core::NodeId {
    let id = scene.allocate_id();
    let mesh = generate_mesh(&recipe).unwrap();
    let add =
        AddNode::new(id, "belt", NodeKind::Mesh(PrimitiveKind::Cube)).with_generated(recipe, mesh);
    history.execute(scene, add).unwrap();
    id
}

#[test]
fn a_field_keeps_its_recipe_through_save_and_load_and_undo() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let mut recipe = Recipe::new(ASTEROIDS_ID, 77).unwrap();
    recipe.params.set("count", ParamValue::Int(12_345));
    recipe
        .params
        .set("shape", ParamValue::Choice("cloud".into()));
    let id = add_field(&mut scene, &mut history, recipe.clone());
    let back = scene_from_json(&scene_to_json(&scene).unwrap()).unwrap();
    assert_eq!(back.node(id).unwrap().generator, Some(recipe));
    assert!(
        back.node(id).unwrap().shared_mesh().is_some(),
        "marker mesh"
    );
    history.undo(&mut scene).unwrap();
    assert!(scene.node(id).is_none());
}

/// Writes a demo project (a ringed gas giant inside a belt of 60 000 rocks) to
/// `$SPACE3D_DEMO_OUT`:
/// `SPACE3D_DEMO_OUT=/tmp/ceinture.s3d cargo test -p space3d-core --test asteroids -- --ignored`.
#[test]
#[ignore = "writes a file"]
fn write_the_demo_project() {
    let Some(out) = std::env::var_os("SPACE3D_DEMO_OUT") else {
        return;
    };
    let (mut scene, mut history) = (Scene::new(), History::default());
    let giant = PlanetParams {
        ring: 0.9,
        ..PlanetParams::new(PlanetKind::Gas, 11)
    };
    let id = scene.allocate_id();
    let add = AddNode::new(id, "giant", NodeKind::Mesh(PrimitiveKind::Sphere))
        .with_planet(giant)
        .with_transform(Transform {
            translation: DVec3::ZERO,
            rotation: DQuat::from_rotation_z(0.2),
            scale: DVec3::splat(3.0),
        });
    history.execute(&mut scene, add).unwrap();
    let mut recipe = Recipe::new(ASTEROIDS_ID, 5).unwrap();
    for (name, value) in [
        ("count", ParamValue::Int(60_000)),
        ("radius", ParamValue::Float(16.0)),
        ("inner", ParamValue::Float(0.55)),
        ("thickness", ParamValue::Float(0.12)),
        ("min_size", ParamValue::Float(0.02)),
        ("max_size", ParamValue::Float(0.22)),
    ] {
        recipe.params.set(name, value);
    }
    add_field(&mut scene, &mut history, recipe);
    std::fs::write(out, scene_to_json(&scene).unwrap()).unwrap();
}
