//! Project format v32: a mesh keeps its own shading normals through save and load.

use glam::Vec3;
use serde_json::{Value, json};
use space3d_core::{
    AddNode, History, NodeKind, PrimitiveKind, ProjectError, Scene, SetMesh, SharedMesh,
    scene_from_json, scene_to_json,
};

/// A cube shaded like the sphere it stands for: each corner's normal is its position's direction.
fn smooth() -> SharedMesh {
    let mut mesh = PrimitiveKind::Cube.mesh().clone();
    let normals = mesh
        .flat_mesh()
        .positions
        .iter()
        .map(|p| Vec3::from(*p).normalize().to_array())
        .collect();
    assert!(mesh.set_corner_normals(normals));
    SharedMesh::new(mesh)
}

fn scene_with(meshes: &[(&str, SharedMesh)]) -> Scene {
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
        history
            .execute(&mut scene, SetMesh::new(id, mesh.clone()))
            .unwrap();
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
fn stored_normals_survive_save_and_load() {
    let mesh = smooth();
    let plain = SharedMesh::new(PrimitiveKind::Cube.mesh().clone());
    let scene = scene_with(&[("solo", mesh.clone()), ("plain", plain)]);
    let d = doc(&scene);
    let nodes = d["scene"]["nodes"].as_array().unwrap();
    let normals = |name: &str| {
        nodes.iter().find(|n| n["name"] == name).unwrap()["mesh"]
            .get("normals")
            .cloned()
    };
    assert_eq!(
        normals("solo").unwrap().as_array().unwrap().len(),
        mesh.halfedge_count()
    );
    assert!(normals("plain").is_none(), "no normals, nothing written");

    let loaded = scene_from_json(&scene_to_json(&scene).unwrap()).unwrap();
    let back = mesh_of(&loaded, "solo");
    assert_eq!(back.corner_normals(), mesh.corner_normals());
    assert_eq!(back.flat_mesh().normals, mesh.flat_mesh().normals);
    assert!(back.flat_mesh().custom_normals);
    assert!(!mesh_of(&loaded, "plain").has_corner_normals());
}

#[test]
fn a_shared_smooth_mesh_is_written_once_with_its_normals() {
    let mesh = smooth();
    let scene = scene_with(&[("a", mesh.clone()), ("b", mesh.clone())]);
    let d = doc(&scene);
    assert_eq!(d["scene"]["meshes"].as_array().unwrap().len(), 1);
    assert!(d["scene"]["meshes"][0]["normals"].is_array());
    let loaded = scene_from_json(&scene_to_json(&scene).unwrap()).unwrap();
    let (a, b) = (mesh_of(&loaded, "a"), mesh_of(&loaded, "b"));
    assert_eq!(a.id(), b.id());
    assert_eq!(a.corner_normals(), mesh.corner_normals());
}

#[test]
fn a_version_31_file_loads_without_normals() {
    let mut d = doc(&scene_with(&[("a", smooth())]));
    // What v31 wrote: the same mesh without the field.
    d["scene"]["nodes"][0]["mesh"]
        .as_object_mut()
        .unwrap()
        .remove("normals");
    d["version"] = json!(31);
    let loaded = scene_from_json(&d.to_string()).unwrap();
    assert!(!mesh_of(&loaded, "a").has_corner_normals());
}

#[test]
fn normals_that_do_not_fit_the_corners_are_rejected() {
    let mut d = doc(&scene_with(&[("a", smooth())]));
    d["scene"]["nodes"][0]["mesh"]["normals"] = json!([[0.0, 1.0, 0.0]]);
    match scene_from_json(&d.to_string()) {
        Err(ProjectError::Invalid(why)) => assert!(why.contains("normals"), "{why}"),
        other => panic!("expected an invalid project, got {other:?}"),
    }
}
