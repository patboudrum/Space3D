//! Project format v29: a mesh held by several nodes is written once and read back as one shared
//! mesh (ADR-0167); older files and malformed libraries behave.

use glam::DVec3;
use serde_json::{Value, json};
use space3d_core::{
    AddNode, History, NodeId, NodeKind, PROJECT_VERSION, PrimitiveKind, ProjectError, Scene,
    SetMesh, SharedMesh, scene_from_json, scene_to_json,
};
use space3d_mesh::{RegionMode, extrude_faces};

fn extruded(distance: f64) -> SharedMesh {
    let cube = PrimitiveKind::Cube.mesh();
    let top = cube
        .faces()
        .find(|&f| cube.face_normal(f).dot(DVec3::Y) > 0.99)
        .unwrap();
    SharedMesh::new(
        extrude_faces(cube, &[top], distance, RegionMode::Region)
            .unwrap()
            .mesh,
    )
}

fn add(scene: &mut Scene, history: &mut History, name: &str, mesh: Option<SharedMesh>) -> NodeId {
    let id = scene.allocate_id();
    history
        .execute(
            scene,
            AddNode::new(id, name, NodeKind::Mesh(PrimitiveKind::Cube)),
        )
        .unwrap();
    if let Some(mesh) = mesh {
        history.execute(scene, SetMesh::new(id, mesh)).unwrap();
    }
    id
}

fn mesh_of(scene: &Scene, name: &str) -> Option<SharedMesh> {
    let (id, _) = scene
        .walk()
        .into_iter()
        .find(|&(id, _)| scene.node(id).is_some_and(|n| n.name == name))
        .unwrap();
    scene.node(id).unwrap().shared_mesh().cloned()
}

/// `a` and `b` share one mesh, `c` has another of its own, `d` is the untouched cube; a second
/// pair `e` / `f` shares a third mesh.
fn sample() -> Scene {
    let mut scene = Scene::new();
    let mut h = History::default();
    let panel = extruded(1.0);
    add(&mut scene, &mut h, "a", Some(panel.clone()));
    add(&mut scene, &mut h, "b", Some(panel));
    add(&mut scene, &mut h, "c", Some(extruded(2.0)));
    add(&mut scene, &mut h, "d", None);
    let bolt = extruded(0.5);
    add(&mut scene, &mut h, "e", Some(bolt.clone()));
    add(&mut scene, &mut h, "f", Some(bolt));
    scene
}

fn doc(scene: &Scene) -> Value {
    serde_json::from_str(&scene_to_json(scene).unwrap()).unwrap()
}

fn node<'a>(d: &'a Value, name: &str) -> &'a Value {
    d["scene"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["name"] == name)
        .unwrap()
}

#[test]
fn shared_meshes_are_written_once_and_stay_shared_after_reload() {
    let scene = sample();
    let text = scene_to_json(&scene).unwrap();
    let d = doc(&scene);

    assert_eq!(d["version"], PROJECT_VERSION);
    assert_eq!(d["scene"]["meshes"].as_array().unwrap().len(), 2);
    assert_eq!(node(&d, "a")["mesh_ref"], 0);
    assert_eq!(node(&d, "b")["mesh_ref"], 0);
    assert_eq!(node(&d, "e")["mesh_ref"], 1, "slots follow first use");
    assert_eq!(node(&d, "f")["mesh_ref"], 1);
    assert!(node(&d, "a").get("mesh").is_none());
    assert!(
        node(&d, "c")["mesh"].is_object(),
        "a lone mesh stays inline"
    );
    assert!(node(&d, "c").get("mesh_ref").is_none());
    assert!(node(&d, "d").get("mesh").is_none() && node(&d, "d").get("mesh_ref").is_none());

    let loaded = scene_from_json(&text).unwrap();
    let id = |name: &str| mesh_of(&loaded, name).unwrap().id();
    assert_eq!(id("a"), id("b"));
    assert_eq!(id("e"), id("f"));
    assert_ne!(id("a"), id("e"));
    assert_ne!(id("a"), id("c"));
    let d_node = loaded
        .walk()
        .into_iter()
        .find(|&(i, _)| loaded.node(i).unwrap().name == "d");
    assert!(loaded.node(d_node.unwrap().0).unwrap().edited.is_none());
    let (a, b) = (
        mesh_of(&loaded, "a").unwrap(),
        mesh_of(&loaded, "b").unwrap(),
    );
    assert!(std::ptr::eq(a.mesh(), b.mesh()), "one allocation");
    assert_eq!(scene_to_json(&loaded).unwrap(), text, "stable output");
}

#[test]
fn the_file_does_not_repeat_a_shared_geometry() {
    let mut shared = Scene::new();
    let mut copies = Scene::new();
    let (mut hs, mut hc) = (History::default(), History::default());
    let panel = extruded(1.0);
    for i in 0..20 {
        add(&mut shared, &mut hs, &format!("p{i}"), Some(panel.clone()));
        // The same geometry, but a different identity each time.
        let copy = SharedMesh::new(panel.mesh().clone());
        add(&mut copies, &mut hc, &format!("p{i}"), Some(copy));
    }
    let (small, big) = (
        scene_to_json(&shared).unwrap().len(),
        scene_to_json(&copies).unwrap().len(),
    );
    assert!(small * 3 < big, "shared {small} bytes vs copies {big}");
    assert!(
        doc(&copies)["scene"].get("meshes").is_none(),
        "unshared meshes make no library"
    );
}

#[test]
fn a_scene_without_instances_has_no_library() {
    let mut scene = Scene::new();
    let mut h = History::default();
    add(&mut scene, &mut h, "a", Some(extruded(1.0)));
    add(&mut scene, &mut h, "b", Some(extruded(1.0)));
    add(&mut scene, &mut h, "c", None);
    let d = doc(&scene);
    assert!(d["scene"].get("meshes").is_none());
    assert!(node(&d, "a")["mesh"].is_object() && node(&d, "b")["mesh"].is_object());
}

#[test]
fn a_version_28_file_with_inline_meshes_still_loads() {
    let mut d = doc(&sample());
    // Rewrite it the way v28 wrote it: every mesh inline, no library.
    let library = d["scene"]["meshes"].take();
    d["scene"].as_object_mut().unwrap().remove("meshes");
    for n in d["scene"]["nodes"].as_array_mut().unwrap() {
        if let Some(slot) = n.as_object_mut().unwrap().remove("mesh_ref") {
            n["mesh"] = library[slot.as_u64().unwrap() as usize].clone();
        }
    }
    d["version"] = json!(28);
    let loaded = scene_from_json(&d.to_string()).unwrap();
    // Old files carry copies: nothing is shared, geometry is intact.
    let (a, b) = (
        mesh_of(&loaded, "a").unwrap(),
        mesh_of(&loaded, "b").unwrap(),
    );
    assert_ne!(a.id(), b.id());
    assert_eq!(a.mesh().to_polygons(), b.mesh().to_polygons());
    assert_eq!(
        a.mesh().to_polygons(),
        mesh_of(&sample(), "a").unwrap().mesh().to_polygons()
    );
    // Saving it again shares nothing and writes a v29 file that reloads the same.
    let again = scene_to_json(&loaded).unwrap();
    assert_eq!(
        scene_to_json(&scene_from_json(&again).unwrap()).unwrap(),
        again
    );
    assert!(doc(&loaded)["scene"].get("meshes").is_none());
}

fn invalid(edit: impl FnOnce(&mut Value)) -> String {
    let mut d = doc(&sample());
    edit(&mut d);
    match scene_from_json(&d.to_string()) {
        Err(ProjectError::Invalid(why)) => why,
        other => panic!("expected an invalid project, got {other:?}"),
    }
}

#[test]
fn malformed_libraries_are_rejected() {
    let why = invalid(|d| d["scene"]["nodes"][0]["mesh_ref"] = json!(7));
    assert!(why.contains("unknown library mesh 7"), "{why}");

    let why = invalid(|d| {
        let inline = d["scene"]["meshes"][0].clone();
        d["scene"]["nodes"][0]["mesh"] = inline;
    });
    assert!(
        why.contains("both an inline mesh and a library mesh"),
        "{why}"
    );

    let why = invalid(|d| d["scene"]["meshes"][1]["faces"] = json!([[0, 1]]));
    assert!(why.contains("library mesh 1 has an invalid mesh"), "{why}");

    let why = invalid(|d| d["scene"]["nodes"][0]["kind"] = json!("group"));
    assert!(why.contains("is not a mesh node"), "{why}");
}
