//! glTF nodes that use the same mesh stay instances of one shared mesh.

mod common;

use common::{TempDir, quad_doc, write_glb};
use serde_json::json;
use space3d_core::{
    History, ImportNodes, NodeId, PrimitiveKind, Scene, SetMesh, SharedMesh, scene_to_json,
};
use space3d_io::{export_model, import_model};

/// A quad mesh used by three nodes: two under a group, one at the top level, plus a second mesh
/// (also a quad, read from the same data) used once.
fn write_instances(path: &std::path::Path) {
    let (mut doc, bin) = quad_doc(4, &[0, 1, 2, 0, 2, 3]);
    let primitive = doc["meshes"][0]["primitives"][0].clone();
    doc["meshes"] =
        json!([{"name": "panel", "primitives": [primitive.clone()]}, {"primitives": [primitive]}]);
    doc["nodes"] = json!([
        {"name": "row", "children": [1, 2], "translation": [0, 0, 5]},
        {"name": "left", "mesh": 0, "translation": [-2, 0, 0]},
        {"name": "right", "mesh": 0, "translation": [2, 0, 0]},
        {"name": "lone", "mesh": 0, "translation": [0, 4, 0]},
        {"name": "other", "mesh": 1},
    ]);
    doc["scenes"] = json!([{"nodes": [0, 3, 4]}]);
    write_glb(path, doc, &bin);
}

fn find(scene: &Scene, name: &str) -> NodeId {
    scene
        .walk()
        .into_iter()
        .map(|(id, _)| id)
        .find(|&id| scene.node(id).is_some_and(|n| n.name == name))
        .unwrap_or_else(|| panic!("no node named {name}"))
}

fn bring_in(path: &std::path::Path) -> (Scene, History, space3d_io::ImportSummary) {
    let model = import_model(path).unwrap();
    let mut scene = Scene::new();
    let mut history = History::default();
    let command = ImportNodes::new(&mut scene, model.roots, model.materials).unwrap();
    history.execute(&mut scene, command).unwrap();
    (scene, history, model.summary)
}

fn shared(scene: &Scene, name: &str) -> SharedMesh {
    scene
        .node(find(scene, name))
        .unwrap()
        .shared_mesh()
        .unwrap()
        .clone()
}

#[test]
fn nodes_using_one_gltf_mesh_share_it() {
    let dir = TempDir::new("instances");
    let path = dir.path("rows.glb");
    write_instances(&path);
    let (scene, _, summary) = bring_in(&path);

    assert_eq!((summary.meshes, summary.shared_meshes), (4, 2));
    assert_eq!(
        summary.faces,
        4 * 2,
        "every instance still counts its faces"
    );
    let (left, right, lone, other) = (
        shared(&scene, "left"),
        shared(&scene, "right"),
        shared(&scene, "lone"),
        shared(&scene, "other"),
    );
    assert_eq!(left.id(), right.id());
    assert_eq!(left.id(), lone.id());
    assert!(std::ptr::eq(left.mesh(), lone.mesh()), "one allocation");
    assert_ne!(left.id(), other.id(), "another glTF mesh stays apart");
    // Each instance keeps its own place.
    let at = |name: &str| {
        scene
            .node(find(&scene, name))
            .unwrap()
            .transform
            .translation
    };
    assert_eq!(at("left").x, -2.0);
    assert_eq!(at("right").x, 2.0);
    assert_eq!(at("lone").y, 4.0);
}

#[test]
fn editing_one_instance_leaves_the_others_alone_and_undo_shares_again() {
    let dir = TempDir::new("instances-edit");
    let path = dir.path("rows.glb");
    write_instances(&path);
    let (mut scene, mut history, _) = bring_in(&path);
    let before = shared(&scene, "right");

    let edited = SharedMesh::new(PrimitiveKind::Cube.mesh().clone());
    let edited_id = edited.id();
    let right = find(&scene, "right");
    history
        .execute(&mut scene, SetMesh::new(right, edited))
        .unwrap();
    assert_eq!(shared(&scene, "right").id(), edited_id);
    assert_eq!(shared(&scene, "left").id(), before.id());
    assert_eq!(shared(&scene, "lone").id(), before.id());

    history.undo(&mut scene).unwrap();
    assert_eq!(shared(&scene, "right").id(), shared(&scene, "left").id());
}

#[test]
fn export_writes_a_shared_mesh_once_and_it_comes_back_shared() {
    let dir = TempDir::new("instances-export");
    let source = dir.path("rows.glb");
    write_instances(&source);
    let (scene, _, _) = bring_in(&source);

    let out = dir.path("again.glb");
    let summary = export_model(&out, &scene).unwrap();
    assert_eq!(summary.meshes, 2, "the three instances are one glTF mesh");
    let (again, _, imported) = bring_in(&out);
    assert_eq!((imported.meshes, imported.shared_meshes), (4, 2));
    assert_eq!(shared(&again, "left").id(), shared(&again, "lone").id());
}

#[test]
fn a_project_file_keeps_the_instances_shared_and_stores_them_once() {
    let dir = TempDir::new("instances-save");
    let source = dir.path("rows.glb");
    write_instances(&source);
    let (scene, _, _) = bring_in(&source);

    let project = dir.path("p.space3d");
    space3d_io::save_project(&project, &scene).unwrap();
    let reloaded = space3d_io::load_project(&project).unwrap();
    assert_eq!(
        scene_to_json(&reloaded).unwrap(),
        scene_to_json(&scene).unwrap()
    );
    // The three instances come back as one mesh again, the other glTF mesh apart.
    let (left, right, lone, other) = (
        shared(&reloaded, "left"),
        shared(&reloaded, "right"),
        shared(&reloaded, "lone"),
        shared(&reloaded, "other"),
    );
    assert_eq!(left.id(), right.id());
    assert_eq!(left.id(), lone.id());
    assert_ne!(left.id(), other.id());
    // One library entry for the three instances; the lone mesh stays inline.
    let file: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&project).unwrap()).unwrap();
    assert_eq!(file["scene"]["meshes"].as_array().unwrap().len(), 1);
}
