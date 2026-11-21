//! Exporting the selection only: the object and its children, where they are in the scene.

mod common;

use common::{TempDir, add};
use glam::{DQuat, DVec3};
use space3d_core::{History, ImportNodes, NodeId, NodeKind, PrimitiveKind, Scene, Transform};
use space3d_io::{ModelIoError, export_model, export_selection, import_model};

/// Each mesh object's name with the distinct world positions of its corners (glTF triangulates,
/// so the corners per face are not comparable), rounded and sorted.
fn shown(scene: &Scene) -> Vec<(String, Vec<DVec3>)> {
    scene
        .walk()
        .into_iter()
        .filter_map(|(id, _)| {
            let node = scene.node(id)?;
            let mesh = node.mesh()?;
            let world = scene.world_matrix(id)?;
            let mut corners: Vec<[i64; 3]> = mesh
                .faces()
                .flat_map(|f| mesh.face_vertices(f).to_vec())
                .map(|v| world.transform_point3(mesh.position(v)))
                .map(|p| [p.x, p.y, p.z].map(|c| (c * 1e4).round() as i64))
                .collect();
            corners.sort_unstable();
            corners.dedup();
            let corners = corners
                .into_iter()
                .map(|c| DVec3::from_array(c.map(|v| v as f64 / 1e4)))
                .collect();
            Some((node.name.clone(), corners))
        })
        .collect()
}

fn names(scene: &Scene) -> Vec<String> {
    shown(scene).into_iter().map(|(name, _)| name).collect()
}

/// A rotated group `ship` holding `hull` and a `wing` that has its own child `tip`, beside a
/// lone `ball`. Returns the scene and the ids of `ship`, `hull`, `wing`.
fn sample() -> (Scene, NodeId, NodeId, NodeId) {
    let mut scene = Scene::new();
    let mut history = History::default();
    let ship = add(
        &mut scene,
        &mut history,
        "ship",
        NodeKind::Group,
        None,
        Transform {
            translation: DVec3::new(1.0, 2.0, 3.0),
            rotation: DQuat::from_rotation_y(0.5),
            scale: DVec3::new(2.0, 2.0, 2.0),
        },
    );
    let hull = add(
        &mut scene,
        &mut history,
        "hull",
        NodeKind::Mesh(PrimitiveKind::Cube),
        Some(ship),
        Transform {
            translation: DVec3::new(0.0, 0.5, 0.0),
            rotation: DQuat::from_rotation_x(0.3),
            scale: DVec3::new(1.0, 2.0, 0.5),
        },
    );
    let wing = add(
        &mut scene,
        &mut history,
        "wing",
        NodeKind::Mesh(PrimitiveKind::Cylinder),
        Some(ship),
        Transform::from_translation(DVec3::new(4.0, 0.0, 0.0)),
    );
    add(
        &mut scene,
        &mut history,
        "tip",
        NodeKind::Mesh(PrimitiveKind::Cone),
        Some(wing),
        Transform::from_translation(DVec3::new(0.0, 1.0, 0.0)),
    );
    add(
        &mut scene,
        &mut history,
        "ball",
        NodeKind::Mesh(PrimitiveKind::Sphere),
        None,
        Transform::from_translation(DVec3::new(-5.0, 1.0, 0.0)),
    );
    (scene, ship, hull, wing)
}

/// Reads `path` back into an empty scene.
fn read_back(path: &std::path::Path) -> Scene {
    let model = import_model(path).unwrap();
    let mut scene = Scene::new();
    let command = ImportNodes::new(&mut scene, model.roots, model.materials).unwrap();
    History::default().execute(&mut scene, command).unwrap();
    scene
}

fn assert_close(got: &[DVec3], want: &[DVec3], what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: corner count");
    for (g, w) in got.iter().zip(want) {
        assert!((*g - *w).length() < 3e-4, "{what}: {g} vs {w}");
    }
}

#[test]
fn one_object_keeps_its_world_place_in_every_format() {
    let (scene, _, hull, _) = sample();
    let want = shown(&scene.extract_subtree(hull).unwrap());
    assert_eq!(want.len(), 1, "only the hull");
    // The reference is the hull as the full scene shows it, not as the copy does.
    let in_scene = shown(&scene)
        .into_iter()
        .find(|(name, _)| name == "hull")
        .unwrap();
    assert_close(&want[0].1, &in_scene.1, "extracted copy");

    let dir = TempDir::new("one");
    for file in ["hull.glb", "hull.gltf", "hull.obj"] {
        let path = dir.path(file);
        let summary = export_selection(&path, &scene, hull).unwrap();
        assert_eq!(summary.meshes, 1, "{file}");
        let back = shown(&read_back(&path));
        assert_eq!(back.len(), 1, "{file}: only the hull was written");
        assert_eq!(back[0].0, "hull", "{file}");
        assert_close(&back[0].1, &in_scene.1, file);
    }
}

#[test]
fn a_group_is_written_with_its_whole_subtree_and_nothing_else() {
    let (scene, ship, _, _) = sample();
    let dir = TempDir::new("group");
    let full = shown(&scene);
    for file in ["ship.glb", "ship.obj"] {
        let path = dir.path(file);
        let summary = export_selection(&path, &scene, ship).unwrap();
        assert_eq!(summary.meshes, 3, "{file}");
        let back = shown(&read_back(&path));
        let mut got: Vec<&str> = back.iter().map(|(n, _)| n.as_str()).collect();
        got.sort_unstable();
        assert_eq!(got, ["hull", "tip", "wing"], "{file}: no ball");
        for (name, corners) in &back {
            let (_, want) = full.iter().find(|(n, _)| n == name).unwrap();
            assert_close(corners, want, &format!("{file} {name}"));
        }
    }
    // The whole-scene export still has the ball.
    export_model(&dir.path("all.glb"), &scene).unwrap();
    assert_eq!(names(&read_back(&dir.path("all.glb"))).len(), 4);
}

#[test]
fn a_child_of_a_sheared_parent_does_not_move() {
    // A rotated, unevenly scaled parent over a rotated child: the child's world matrix has a
    // shear that no translation / rotation / scale can hold.
    let mut scene = Scene::new();
    let mut history = History::default();
    let parent = add(
        &mut scene,
        &mut history,
        "parent",
        NodeKind::Mesh(PrimitiveKind::Cube),
        None,
        Transform {
            translation: DVec3::new(1.0, 0.0, 0.0),
            rotation: DQuat::from_rotation_y(0.6),
            scale: DVec3::new(1.0, 3.0, 1.0),
        },
    );
    let child = add(
        &mut scene,
        &mut history,
        "child",
        NodeKind::Mesh(PrimitiveKind::Cube),
        Some(parent),
        Transform {
            translation: DVec3::new(0.5, 0.5, 0.0),
            rotation: DQuat::from_rotation_z(0.7),
            scale: DVec3::ONE,
        },
    );
    let copy = scene.extract_subtree(child).unwrap();
    assert!(copy.len() > 1, "the ancestors stay, as empty groups");
    assert_eq!(names(&copy), ["child"], "the parent's mesh is not kept");

    let want = shown(&scene)
        .into_iter()
        .find(|(name, _)| name == "child")
        .unwrap();
    assert_close(&shown(&copy)[0].1, &want.1, "extracted copy");
    let dir = TempDir::new("shear");
    for file in ["child.glb", "child.obj"] {
        let path = dir.path(file);
        export_selection(&path, &scene, child).unwrap();
        let back = shown(&read_back(&path));
        assert_eq!(back.len(), 1, "{file}");
        assert_close(&back[0].1, &want.1, file);
    }
}

#[test]
fn nothing_to_write_in_the_selection_leaves_the_file_alone() {
    let (scene, _, _, _) = sample();
    let mut other = Scene::new();
    let mut history = History::default();
    let empty = add(
        &mut other,
        &mut history,
        "empty",
        NodeKind::Group,
        None,
        Transform::IDENTITY,
    );
    let gone = scene.clone().allocate_id();
    let dir = TempDir::new("nothing");
    let path = dir.path("keep.glb");
    std::fs::write(&path, b"precious").unwrap();
    // A group without meshes (here in a scene that has other meshes elsewhere) and a missing id.
    let mut mixed = scene.clone();
    let mut mixed_history = History::default();
    let group = add(
        &mut mixed,
        &mut mixed_history,
        "bare",
        NodeKind::Group,
        None,
        Transform::IDENTITY,
    );
    for (what, scene, node) in [("bare group", &mixed, group), ("missing", &scene, gone)] {
        let err = export_selection(&path, scene, node).unwrap_err();
        assert!(
            matches!(err, ModelIoError::NothingInSelection),
            "{what}: {err}"
        );
    }
    let err = export_selection(&path, &other, empty).unwrap_err();
    assert!(matches!(err, ModelIoError::NothingInSelection), "{err}");
    assert_eq!(std::fs::read(&path).unwrap(), b"precious");
    // A bad extension is still reported as such, not as an empty selection.
    let (scene, ship, _, _) = sample();
    assert!(matches!(
        export_selection(&dir.path("x.stl"), &scene, ship),
        Err(ModelIoError::UnsupportedFormat(_))
    ));
}

#[test]
fn ancestors_kept_for_a_shear_keep_their_order() {
    // Two empty ancestors whose transforms do not commute (a rotation under an uneven scale).
    let mut scene = Scene::new();
    let mut history = History::default();
    let top = add(
        &mut scene,
        &mut history,
        "top",
        NodeKind::Group,
        None,
        Transform {
            translation: DVec3::new(0.0, 1.0, 0.0),
            rotation: DQuat::from_rotation_z(0.4),
            scale: DVec3::new(3.0, 1.0, 1.0),
        },
    );
    let middle = add(
        &mut scene,
        &mut history,
        "middle",
        NodeKind::Group,
        Some(top),
        Transform {
            translation: DVec3::new(1.0, 0.0, 0.0),
            rotation: DQuat::from_rotation_y(0.9),
            scale: DVec3::ONE,
        },
    );
    let leaf = add(
        &mut scene,
        &mut history,
        "leaf",
        NodeKind::Mesh(PrimitiveKind::Cube),
        Some(middle),
        Transform::from_translation(DVec3::new(0.0, 2.0, 0.0)),
    );
    let copy = scene.extract_subtree(leaf).unwrap();
    assert_eq!(copy.len(), 3);
    assert_eq!(copy.children(None), [top], "the top ancestor is the root");
    assert_eq!(copy.children(Some(top)), [middle]);
    assert_eq!(copy.children(Some(middle)), [leaf]);
    let want = shown(&scene);
    assert_close(&shown(&copy)[0].1, &want[0].1, "extracted copy");
}
