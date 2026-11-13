//! A city node (P3.7b): ground mesh + the materials of its buildings, kept on the node and in
//! the project file (format version 6).

use serde_json::{Value, json};
use space3d_core::{
    AddNode, History, NodeId, NodeKind, PROJECT_VERSION, PrimitiveKind, Recipe, Scene,
    SetGenerated, Surface, generate_mesh, scene_from_json, scene_to_json,
};

fn city(seed: u64) -> Recipe {
    Recipe::new("city", seed).unwrap()
}

fn add(scene: &mut Scene, history: &mut History, recipe: &Recipe) -> NodeId {
    let id = scene.allocate_id();
    let mesh = generate_mesh(recipe).unwrap();
    let node = AddNode::new(id, "City", NodeKind::Mesh(PrimitiveKind::Cube))
        .with_generated(recipe.clone(), mesh);
    history.execute(scene, node).unwrap();
    id
}

#[test]
fn a_city_gets_the_materials_of_its_buildings_and_its_ground() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let id = add(&mut scene, &mut history, &city(1));
    let node = scene.node(id).unwrap();
    let surfaces: Vec<Surface> = node.surface_materials.iter().map(|(s, _)| *s).collect();
    for s in [
        Surface::Hull,
        Surface::Trim,
        Surface::Window,
        Surface::Beacon,
    ] {
        assert!(surfaces.contains(&s), "{s:?} in {surfaces:?}");
    }
    // Windows glow even though no face of the ground is a window.
    let window = node
        .surface_materials
        .iter()
        .find(|(s, _)| *s == Surface::Window)
        .unwrap()
        .1;
    assert!(scene.material(window).unwrap().emission_strength > 0.0);
    assert_eq!(scene.materials().count(), 4);
    // The ground itself is all "trim"; the object keeps the hull look.
    assert_eq!(node.face_materials.len(), 6);
    assert!(node.material.is_some());

    history.undo(&mut scene).unwrap();
    assert_eq!(
        scene.materials().count(),
        0,
        "undo removes what was created"
    );
}

#[test]
fn changing_the_recipe_keeps_the_links_and_undo_restores_them() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let id = add(&mut scene, &mut history, &city(1));
    let before = scene.node(id).unwrap().surface_materials.clone();
    let mut next = city(2);
    next.params.set("blocks", space3d_core::ParamValue::Int(12));
    let mesh = generate_mesh(&next).unwrap();
    history
        .execute(&mut scene, SetGenerated::new(id, next, mesh))
        .unwrap();
    assert_eq!(scene.node(id).unwrap().surface_materials, before);
    assert_eq!(
        scene.materials().count(),
        4,
        "reused by name, not duplicated"
    );
    history.undo(&mut scene).unwrap();
    assert_eq!(scene.node(id).unwrap().surface_materials, before);
}

#[test]
fn a_city_survives_a_save_and_a_load() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let id = add(&mut scene, &mut history, &city(5));
    let text = scene_to_json(&scene).unwrap();
    let doc: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["version"], PROJECT_VERSION);
    assert_eq!(PROJECT_VERSION, 6);
    assert_eq!(doc["scene"]["nodes"][0]["generator"]["generator"], "city");
    assert_eq!(
        doc["scene"]["nodes"][0]["surface_materials"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    // The file holds the recipe and the ground, never the buildings.
    assert!(text.len() < 8_000, "{} bytes", text.len());
    let loaded = scene_from_json(&text).unwrap();
    let (a, b) = (scene.node(id).unwrap(), loaded.node(id).unwrap());
    assert_eq!(a.generator, b.generator);
    assert_eq!(a.surface_materials, b.surface_materials);
    assert_eq!(scene_to_json(&loaded).unwrap(), text, "stable round-trip");
}

#[test]
fn version_5_files_still_load_and_inconsistent_links_are_refused() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    add(&mut scene, &mut history, &Recipe::new("ship", 1).unwrap());
    let mut doc: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    doc["version"] = json!(5);
    assert!(scene_from_json(&doc.to_string()).is_ok());

    let (mut scene, mut history) = (Scene::new(), History::default());
    add(&mut scene, &mut history, &city(1));
    let good: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    for (what, links) in [
        ("unknown surface", json!([["nope", 0]])),
        ("unknown material", json!([["hull", 999]])),
        ("repeated surface", json!([["hull", 0], ["hull", 0]])),
    ] {
        let mut bad = good.clone();
        bad["scene"]["nodes"][0]["surface_materials"] = links;
        assert!(scene_from_json(&bad.to_string()).is_err(), "{what}");
    }
    let mut orphan = good.clone();
    orphan["scene"]["nodes"][0]["generator"] = Value::Null;
    assert!(
        scene_from_json(&orphan.to_string()).is_err(),
        "links without a generator"
    );
}

/// Writes a project with a city to `$SPACE3D_DEMO_OUT` (blocks per side in `$SPACE3D_DEMO_BLOCKS`,
/// 170 = 115 000 buildings by default), for the documentation capture:
/// `SPACE3D_DEMO_OUT=/tmp/city.s3d cargo test -p space3d-core --test city_node -- --ignored`.
#[test]
#[ignore = "writes a demo project"]
fn write_the_demo_project() {
    let Some(out) = std::env::var_os("SPACE3D_DEMO_OUT") else {
        return;
    };
    let (mut scene, mut history) = (Scene::new(), History::default());
    let blocks = std::env::var("SPACE3D_DEMO_BLOCKS")
        .ok()
        .and_then(|b| b.parse().ok())
        .unwrap_or(170);
    let mut recipe = city(7);
    recipe
        .params
        .set("blocks", space3d_core::ParamValue::Int(blocks));
    let id = scene.allocate_id();
    let names = [
        (Surface::Hull, "Coque"),
        (Surface::Trim, "Chaussée et finitions"),
        (Surface::Window, "Fenêtres éclairées"),
        (Surface::Beacon, "Balise"),
    ]
    .map(|(s, n)| (s, n.to_owned()));
    let mesh = generate_mesh(&recipe).unwrap().named(names);
    let node =
        AddNode::new(id, "Ville", NodeKind::Mesh(PrimitiveKind::Cube)).with_generated(recipe, mesh);
    history.execute(&mut scene, node).unwrap();
    std::fs::write(out, scene_to_json(&scene).unwrap()).unwrap();
}
