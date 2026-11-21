//! Project format v30: a mesh keeps its own texture coordinates through save and load.

use serde_json::{Value, json};
use space3d_core::{
    AddNode, History, NodeKind, PrimitiveKind, ProjectError, Scene, SetMesh, SharedMesh,
    scene_from_json, scene_to_json,
};

/// A cube whose corner `i` has the UV `(i / 100, 1 - i / 100)`.
fn textured() -> SharedMesh {
    let mut mesh = PrimitiveKind::Cube.mesh().clone();
    let uvs = (0..mesh.halfedge_count())
        .map(|i| [i as f32 / 100.0, 1.0 - i as f32 / 100.0])
        .collect();
    assert!(mesh.set_corner_uvs(uvs));
    SharedMesh::new(mesh)
}

fn scene_with(meshes: &[(&str, Option<SharedMesh>)]) -> Scene {
    let mut scene = Scene::new();
    let mut history = History::default();
    for (name, mesh) in meshes {
        let id = scene.allocate_id();
        history
            .execute(
                &mut scene,
                AddNode::new(id, *name, NodeKind::Mesh(PrimitiveKind::Cube)),
            )
            .unwrap();
        if let Some(mesh) = mesh {
            history
                .execute(&mut scene, SetMesh::new(id, mesh.clone()))
                .unwrap();
        }
    }
    scene
}

fn doc(scene: &Scene) -> Value {
    serde_json::from_str(&scene_to_json(scene).unwrap()).unwrap()
}

fn mesh_of(scene: &Scene, name: &str) -> SharedMesh {
    let (id, _) = scene
        .walk()
        .into_iter()
        .find(|&(id, _)| scene.node(id).is_some_and(|n| n.name == name))
        .unwrap();
    scene.node(id).unwrap().shared_mesh().unwrap().clone()
}

#[test]
fn stored_uvs_survive_save_and_load() {
    let mesh = textured();
    let scene = scene_with(&[
        ("solo", Some(mesh.clone())),
        (
            "plain",
            Some(SharedMesh::new(PrimitiveKind::Cube.mesh().clone())),
        ),
    ]);
    let d = doc(&scene);
    let nodes = d["scene"]["nodes"].as_array().unwrap();
    let uvs = |name: &str| {
        nodes.iter().find(|n| n["name"] == name).unwrap()["mesh"]
            .get("uvs")
            .cloned()
    };
    assert_eq!(
        uvs("solo").unwrap().as_array().unwrap().len(),
        mesh.halfedge_count()
    );
    assert!(uvs("plain").is_none(), "no UVs, nothing written");

    let loaded = scene_from_json(&scene_to_json(&scene).unwrap()).unwrap();
    let back = mesh_of(&loaded, "solo");
    assert_eq!(back.corner_uvs(), mesh.corner_uvs());
    assert_eq!(back.flat_mesh().uvs, mesh.flat_mesh().uvs);
    assert!(!mesh_of(&loaded, "plain").has_corner_uvs());
}

#[test]
fn a_shared_textured_mesh_is_written_once_with_its_uvs() {
    let mesh = textured();
    let scene = scene_with(&[("a", Some(mesh.clone())), ("b", Some(mesh.clone()))]);
    let d = doc(&scene);
    assert_eq!(d["scene"]["meshes"].as_array().unwrap().len(), 1);
    assert!(d["scene"]["meshes"][0]["uvs"].is_array());
    let loaded = scene_from_json(&scene_to_json(&scene).unwrap()).unwrap();
    let (a, b) = (mesh_of(&loaded, "a"), mesh_of(&loaded, "b"));
    assert_eq!(a.id(), b.id());
    assert_eq!(a.corner_uvs(), mesh.corner_uvs());
}

#[test]
fn a_version_29_file_loads_without_uvs() {
    let mut d = doc(&scene_with(&[("a", Some(textured()))]));
    // What v29 wrote: the same mesh without the field.
    d["scene"]["nodes"][0]["mesh"]
        .as_object_mut()
        .unwrap()
        .remove("uvs");
    d["version"] = json!(29);
    let loaded = scene_from_json(&d.to_string()).unwrap();
    let mesh = mesh_of(&loaded, "a");
    assert!(!mesh.has_corner_uvs());
    assert_eq!(
        mesh.halfedge_count(),
        PrimitiveKind::Cube.mesh().clone().halfedge_count()
    );
}

#[test]
fn uvs_that_do_not_fit_the_corners_are_rejected() {
    let mut d = doc(&scene_with(&[("a", Some(textured()))]));
    d["scene"]["nodes"][0]["mesh"]["uvs"] = json!([[0.0, 0.0], [1.0, 1.0]]);
    match scene_from_json(&d.to_string()) {
        Err(ProjectError::Invalid(why)) => assert!(why.contains("texture coordinates"), "{why}"),
        other => panic!("expected an invalid project, got {other:?}"),
    }
}
