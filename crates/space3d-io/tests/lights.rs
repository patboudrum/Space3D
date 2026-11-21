//! glTF lights (`KHR_lights_punctual`): read from other tools, written and read back exactly.

mod common;

use std::f64::consts::FRAC_1_SQRT_2;

use common::{TempDir, add, quad_doc, write_glb};
use glam::{DQuat, DVec3};
use serde_json::{Value, json};
use space3d_core::{
    AddNode, History, ImportNodes, LightKind, LightParams, NodeId, NodeKind, Scene, Transform,
};
use space3d_io::{ImportSummary, export_model, import_model};

fn bring_in(path: &std::path::Path) -> (Scene, History, ImportSummary) {
    let model = import_model(path).unwrap();
    let mut scene = Scene::new();
    let mut history = History::default();
    let command = ImportNodes::new(&mut scene, model.roots, model.materials).unwrap();
    history.execute(&mut scene, command).unwrap();
    (scene, history, model.summary)
}

fn find(scene: &Scene, name: &str) -> NodeId {
    scene
        .walk()
        .into_iter()
        .map(|(id, _)| id)
        .find(|&id| scene.node(id).is_some_and(|n| n.name == name))
        .unwrap_or_else(|| panic!("no node named {name}"))
}

fn light(scene: &Scene, name: &str) -> LightParams {
    scene
        .node(find(scene, name))
        .unwrap()
        .light
        .unwrap_or_else(|| panic!("{name} is not a light"))
}

/// A file as another tool writes it: no `extras`, a spot, values out of range, and a light on a
/// node that also carries a mesh.
fn foreign_file(path: &std::path::Path) {
    let (mut doc, bin) = quad_doc(4, &[0, 1, 2, 0, 2, 3]);
    doc["extensionsUsed"] = json!(["KHR_lights_punctual"]);
    doc["extensions"] = json!({"KHR_lights_punctual": {"lights": [
        {"type": "directional", "color": [1.0, 0.5, 0.25], "intensity": 2.5},
        {"type": "point", "intensity": 4000.0},
        {"type": "spot", "intensity": 10.0, "spot": {"outerConeAngle": 0.5}},
        {"type": "point", "intensity": 100.0},
    ]}});
    doc["nodes"] = json!([
        {"name": "sun", "extensions": {"KHR_lights_punctual": {"light": 0}},
         "rotation": [-FRAC_1_SQRT_2 as f32, 0.0, 0.0, FRAC_1_SQRT_2 as f32]},
        {"name": "bulb", "extensions": {"KHR_lights_punctual": {"light": 1}}, "translation": [1, 2, 3]},
        {"name": "spot", "extensions": {"KHR_lights_punctual": {"light": 2}}},
        {"name": "lamp", "mesh": 0, "extensions": {"KHR_lights_punctual": {"light": 3}}},
    ]);
    doc["scenes"] = json!([{"nodes": [0, 1, 2, 3]}]);
    write_glb(path, doc, &bin);
}

#[test]
fn lights_from_another_tool_become_light_nodes() {
    let dir = TempDir::new("lights-foreign");
    let path = dir.path("lit.glb");
    foreign_file(&path);
    let (mut scene, mut history, summary) = bring_in(&path);

    assert_eq!((summary.lights, summary.adjusted_lights), (4, 1));
    let sun = light(&scene, "sun");
    assert_eq!(sun.kind, LightKind::Sun);
    assert_eq!((sun.color, sun.intensity), ([1.0, 0.5, 0.25], 2.5));
    let bulb = light(&scene, "bulb");
    assert_eq!((bulb.kind, bulb.intensity), (LightKind::Point, 4000.0));
    assert_eq!(light(&scene, "spot").kind, LightKind::Point);
    assert_eq!(
        scene.node(find(&scene, "sun")).unwrap().transform.rotation,
        DQuat::from_xyzw(
            -f64::from(FRAC_1_SQRT_2 as f32),
            0.0,
            0.0,
            f64::from(FRAC_1_SQRT_2 as f32)
        )
        .normalize()
    );
    assert_eq!(
        scene
            .node(find(&scene, "bulb"))
            .unwrap()
            .transform
            .translation,
        DVec3::new(1.0, 2.0, 3.0)
    );

    // The mesh node stays a mesh; its light is a child group that follows it.
    let lamp = scene.node(find(&scene, "lamp")).unwrap();
    assert!(lamp.light.is_none() && matches!(lamp.kind, NodeKind::Mesh(_)));
    let child = scene.node(lamp.children[0]).unwrap();
    assert_eq!(
        (child.kind, child.light.map(|l| l.intensity)),
        (NodeKind::Group, Some(100.0))
    );
    assert_eq!(scene.lights().len(), 4);

    history.undo(&mut scene).unwrap();
    assert!(scene.is_empty(), "one undo step removes the lights too");
}

#[test]
fn an_over_bright_sun_is_clamped_and_reported() {
    let dir = TempDir::new("lights-clamp");
    let path = dir.path("bright.glb");
    let (mut doc, bin) = quad_doc(4, &[0, 1, 2, 0, 2, 3]);
    doc["extensions"] = json!({"KHR_lights_punctual": {"lights": [
        {"type": "directional", "intensity": 683.0},
    ]}});
    doc["nodes"] = json!([
        {"name": "sun", "extensions": {"KHR_lights_punctual": {"light": 0}}},
        {"name": "panel", "mesh": 0},
    ]);
    doc["scenes"] = json!([{"nodes": [0, 1]}]);
    write_glb(&path, doc, &bin);
    let (scene, _, summary) = bring_in(&path);
    assert_eq!(
        light(&scene, "sun").intensity,
        LightKind::Sun.max_intensity()
    );
    assert_eq!((summary.lights, summary.adjusted_lights), (1, 1));
}

fn sample_scene() -> (Scene, Vec<(&'static str, LightParams, Transform)>) {
    let mut scene = Scene::new();
    let mut history = History::default();
    let mut expected = Vec::new();
    let kinds = [
        ("key", LightKind::Sun),
        ("fill", LightKind::Point),
        ("panel", LightKind::Area),
    ];
    for (i, (name, kind)) in kinds.into_iter().enumerate() {
        let mut params = LightParams::new(kind);
        params.color = [0.25, 0.5, 0.75];
        params.intensity = 1.5 + i as f32;
        params.size = 0.5 + i as f32;
        params.height = 0.25 + i as f32;
        let transform = Transform {
            translation: DVec3::new(i as f64, 2.0, -3.0),
            rotation: DQuat::from_rotation_x(0.5 * (i as f64 + 1.0)),
            scale: DVec3::ONE,
        };
        let id = scene.allocate_id();
        history
            .execute(
                &mut scene,
                AddNode::new(id, name, NodeKind::Group)
                    .with_light(params)
                    .with_transform(transform),
            )
            .unwrap();
        expected.push((name, params, transform));
    }
    (scene, expected)
}

#[test]
fn lights_round_trip_exactly_with_or_without_geometry() {
    let dir = TempDir::new("lights-round");
    let (mut scene, expected) = sample_scene();
    // Lights alone: a valid file with no geometry at all.
    for file in ["lights.glb", "lights.gltf"] {
        let path = dir.path(file);
        let summary = export_model(&path, &scene).unwrap();
        assert_eq!((summary.lights, summary.meshes), (3, 0));
        let (back, _, imported) = bring_in(&path);
        assert_eq!(
            (imported.lights, imported.adjusted_lights, imported.meshes),
            (3, 0, 0)
        );
        for (name, params, transform) in &expected {
            assert_eq!(light(&back, name), *params, "{name} in {file}");
            let got = back.node(find(&back, name)).unwrap().transform;
            assert!((got.translation - transform.translation).length() < 1e-6);
            assert!(got.rotation.angle_between(transform.rotation) < 1e-6);
        }
    }
    // Next to a mesh, and the file declares the extension it uses.
    let mut history = History::default();
    add(
        &mut scene,
        &mut history,
        "box",
        NodeKind::Mesh(space3d_core::PrimitiveKind::Cube),
        None,
        Transform::IDENTITY,
    );
    let path = dir.path("mixed.gltf");
    export_model(&path, &scene).unwrap();
    let doc: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(doc["extensionsUsed"], json!(["KHR_lights_punctual"]));
    let lights = doc["extensions"]["KHR_lights_punctual"]["lights"]
        .as_array()
        .unwrap();
    assert_eq!(lights.len(), 3);
    assert_eq!(lights[0]["type"], "directional");
    assert_eq!(
        lights[2]["type"], "point",
        "an area light is written as a point light"
    );
    let (back, _, imported) = bring_in(&path);
    assert_eq!((imported.lights, imported.meshes), (3, 1));
    assert_eq!(light(&back, "panel").kind, LightKind::Area);
}

#[test]
fn a_file_with_neither_lights_nor_meshes_is_still_refused() {
    let dir = TempDir::new("lights-none");
    let path = dir.path("empty.glb");
    assert!(export_model(&path, &Scene::new()).is_err());
    assert!(!path.exists());
}
