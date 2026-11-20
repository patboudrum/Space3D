//! glTF and OBJ export, and import round-trips through the real file system.

mod common;

use std::path::Path;

use common::{TempDir, add};
use glam::{DQuat, DVec3};
use serde_json::{Value, json};
use space3d_core::{
    ArrayParams, Axis, History, ImportNodes, ImportedNode, MeshOp, MirrorParams, Modifier,
    ModifierKind, NodeId, NodeKind, PrimitiveKind, Scene, SetMesh, SetModifiers, SetTransform,
    Transform, edit_face,
};
use space3d_io::{ModelIoError, export_model, import_model};

/// A group holding an extruded cube, a mirrored-scale cylinder and an arrayed cone, plus a lone
/// sphere: hierarchy, edited meshes, modifiers and a negative scale in one scene.
fn sample() -> Scene {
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
            scale: DVec3::ONE,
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
            rotation: DQuat::IDENTITY,
            scale: DVec3::new(1.0, 2.0, 0.5),
        },
    );
    let edit = edit_face(&scene, hull, 0, MeshOp::Extrude, 0.7).unwrap();
    history
        .execute(&mut scene, SetMesh::new(hull, edit.mesh))
        .unwrap();
    add(
        &mut scene,
        &mut history,
        "flipped wing",
        NodeKind::Mesh(PrimitiveKind::Cylinder),
        Some(ship),
        Transform {
            scale: DVec3::new(-1.0, 1.0, 1.0),
            ..Transform::from_translation(DVec3::new(4.0, 0.0, 0.0))
        },
    );
    let engines = add(
        &mut scene,
        &mut history,
        "engines",
        NodeKind::Mesh(PrimitiveKind::Cone),
        Some(ship),
        Transform::from_translation(DVec3::new(0.0, -3.0, 0.0)),
    );
    history
        .execute(
            &mut scene,
            SetModifiers::new(
                engines,
                vec![
                    Modifier::new(ModifierKind::Array(ArrayParams {
                        count: 3,
                        relative: DVec3::X * 1.5,
                        constant: DVec3::ZERO,
                        ..ArrayParams::default()
                    })),
                    Modifier::new(ModifierKind::Mirror(MirrorParams {
                        axis: Axis::Y,
                        ..MirrorParams::default()
                    })),
                ],
            ),
        )
        .unwrap();
    add(
        &mut scene,
        &mut history,
        "ball",
        NodeKind::Mesh(PrimitiveKind::Sphere),
        None,
        Transform::from_translation(DVec3::new(-5.0, 1.0, 0.0)),
    );
    scene
}

/// Mesh nodes in walk order with what is shown: name, world positions per face, world matrix.
fn shown(scene: &Scene) -> Vec<(String, Vec<Vec<DVec3>>)> {
    scene
        .walk()
        .into_iter()
        .filter_map(|(id, _)| {
            let node = scene.node(id)?;
            let mesh = node.mesh()?;
            let world = scene.world_matrix(id)?;
            let faces = mesh
                .faces()
                .map(|f| {
                    mesh.face_vertices(f)
                        .iter()
                        .map(|&v| world.transform_point3(mesh.position(v)))
                        .collect()
                })
                .collect();
            Some((node.name.clone(), faces))
        })
        .collect()
}

fn glb_json(bytes: &[u8]) -> Value {
    assert_eq!(&bytes[..4], b"glTF");
    assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 2);
    assert_eq!(
        u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize,
        bytes.len(),
        "GLB length field"
    );
    let json_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    assert_eq!(json_len % 4, 0, "JSON chunk is padded");
    assert_eq!(&bytes[16..20], b"JSON");
    serde_json::from_slice(&bytes[20..20 + json_len]).unwrap()
}

#[test]
fn obj_round_trip_is_exact() {
    let dir = TempDir::new("obj");
    let path = dir.path("ship.obj");
    let scene = sample();
    let summary = export_model(&path, &scene).unwrap();
    assert_eq!(summary.meshes, 4);

    let model = import_model(&path).unwrap();
    assert_eq!(model.summary.split_meshes, 0);
    assert_eq!(model.summary.dropped_faces, 0);
    let expected = shown(&scene);
    assert_eq!(model.roots.len(), expected.len());
    for (root, (name, faces)) in model.roots.iter().zip(&expected) {
        assert_eq!(&root.name, name);
        let mesh = root.mesh.as_ref().unwrap();
        mesh.validate().unwrap();
        assert_eq!(mesh.face_count(), faces.len(), "{name}");
        for (face, want) in mesh.faces().zip(faces) {
            let got: Vec<DVec3> = mesh
                .face_vertices(face)
                .iter()
                .map(|&v| mesh.position(v))
                .collect();
            // Text is the shortest decimal that reads back as the same f64: bit-exact. A
            // mirroring transform is wound back, so that face comes out in reverse order.
            let want: Vec<DVec3> = if name == "flipped wing" {
                want.iter().rev().copied().collect()
            } else {
                want.clone()
            };
            assert_eq!(got.len(), want.len());
            let start = got.iter().position(|p| *p == want[0]).unwrap();
            let turned: Vec<DVec3> = got
                .iter()
                .cycle()
                .skip(start)
                .take(got.len())
                .copied()
                .collect();
            assert_eq!(turned, want, "{name}");
        }
        // The mirrored-scale cylinder was wound back, so no mesh comes out inside out.
        assert!(mesh.signed_volume() > 0.0, "{name} is inside out");
    }
}

#[test]
fn obj_keeps_polygons_and_names_stay_on_one_line() {
    let dir = TempDir::new("obj-names");
    let mut scene = Scene::new();
    let mut history = History::default();
    add(
        &mut scene,
        &mut history,
        "two\nlines  ",
        NodeKind::Mesh(PrimitiveKind::Cube),
        None,
        Transform::IDENTITY,
    );
    add(
        &mut scene,
        &mut history,
        "   ",
        NodeKind::Mesh(PrimitiveKind::Plane),
        None,
        Transform::IDENTITY,
    );
    let path = dir.path("n.obj");
    export_model(&path, &scene).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("o two_lines\n"), "{text}");
    assert!(text.contains("o Object\n"));
    // Quads stay quads: 6 cube faces and 16 plane faces, none split into triangles.
    assert!(
        text.lines()
            .filter(|l| l.starts_with("f "))
            .all(|l| l.split(' ').count() == 5)
    );
    let model = import_model(&path).unwrap();
    assert_eq!(model.summary.faces, 6 + 16);
}

#[test]
fn gltf_round_trip_keeps_hierarchy_and_geometry() {
    let dir = TempDir::new("gltf");
    let scene = sample();
    for file in ["ship.glb", "ship.gltf"] {
        let path = dir.path(file);
        let summary = export_model(&path, &scene).unwrap();
        assert_eq!(summary.meshes, 4);
        let model = import_model(&path).unwrap();
        assert_eq!(model.summary.split_meshes, 0, "{file}");
        assert_eq!(model.summary.nodes, scene.len());
        // Same tree: names, local transforms (f32 precision) and shapes.
        let roots = scene.children(None);
        assert_eq!(model.roots.len(), roots.len());
        for (imported, &id) in model.roots.iter().zip(roots) {
            compare(&scene, id, imported, file);
        }
    }
}

fn compare(scene: &Scene, id: NodeId, imported: &ImportedNode, file: &str) {
    let node = scene.node(id).unwrap();
    assert_eq!(imported.name, node.name, "{file}");
    let (a, b) = (&imported.transform, &node.transform);
    assert!(
        (a.translation - b.translation).length() < 1e-5,
        "{file} {}",
        node.name
    );
    assert!((a.scale - b.scale).length() < 1e-5);
    assert!(a.rotation.angle_between(b.rotation) < 1e-5);
    match (node.mesh(), &imported.mesh) {
        (Some(want), Some(got)) => {
            got.validate().unwrap();
            // Every face became triangles: same surface and volume, within f32 rounding.
            let tolerance = 1e-5 * want.surface_area().max(1.0);
            assert!((got.surface_area() - want.surface_area()).abs() < tolerance);
            assert!((got.signed_volume() - want.signed_volume()).abs() < tolerance);
            assert_eq!(got.face_count(), want.triangulate().len(), "{}", node.name);
        }
        (None, None) => {}
        other => panic!(
            "mesh presence differs for {}: {}",
            node.name,
            other.0.is_some()
        ),
    }
    let kids = scene.children(Some(id));
    assert_eq!(imported.children.len(), kids.len());
    for (child, &kid) in imported.children.iter().zip(kids) {
        compare(scene, kid, child, file);
    }
}

#[test]
fn export_shows_what_the_viewport_shows_and_shares_meshes() {
    let dir = TempDir::new("shared");
    let mut scene = Scene::new();
    let mut history = History::default();
    // Two untouched cubes share one primitive mesh; the third carries a modifier stack.
    for x in [0.0, 5.0] {
        add(
            &mut scene,
            &mut history,
            "cube",
            NodeKind::Mesh(PrimitiveKind::Cube),
            None,
            Transform::from_translation(DVec3::new(x, 0.0, 0.0)),
        );
    }
    let arrayed = add(
        &mut scene,
        &mut history,
        "arrayed",
        NodeKind::Mesh(PrimitiveKind::Cube),
        None,
        Transform::IDENTITY,
    );
    history
        .execute(
            &mut scene,
            SetModifiers::new(
                arrayed,
                vec![Modifier::new(ModifierKind::Array(ArrayParams {
                    count: 3,
                    relative: DVec3::X,
                    constant: DVec3::ZERO,
                    ..ArrayParams::default()
                }))],
            ),
        )
        .unwrap();
    let path = dir.path("shared.glb");
    let summary = export_model(&path, &scene).unwrap();
    assert_eq!((summary.meshes, summary.faces), (2, 12 + 36));
    let json = glb_json(&std::fs::read(&path).unwrap());
    assert_eq!(json["nodes"].as_array().unwrap().len(), 3);
    assert_eq!(json["meshes"].as_array().unwrap().len(), 2);
    assert_eq!(json["nodes"][0]["mesh"], json["nodes"][1]["mesh"]);
    assert_eq!(json["asset"]["version"], "2.0");
    // Required by the spec for POSITION accessors.
    assert_eq!(json["accessors"][0]["min"], json!([-1.0, -1.0, -1.0]));
    assert_eq!(json["accessors"][0]["max"], json!([1.0, 1.0, 1.0]));
}

#[test]
fn nothing_to_export_and_bad_extensions_are_refused() {
    let dir = TempDir::new("refuse");
    let mut scene = Scene::new();
    let mut history = History::default();
    add(
        &mut scene,
        &mut history,
        "empty",
        NodeKind::Group,
        None,
        Transform::IDENTITY,
    );
    let path = dir.path("keep.glb");
    std::fs::write(&path, b"precious").unwrap();
    for target in ["keep.glb", "keep.obj", "keep.gltf"] {
        let err = export_model(&dir.path(target), &scene).unwrap_err();
        assert!(matches!(err, ModelIoError::NothingToExport), "{err}");
    }
    assert_eq!(std::fs::read(&path).unwrap(), b"precious");
    assert!(!dir.path("keep.obj").exists());
    assert!(matches!(
        export_model(&dir.path("x.stl"), &sample()),
        Err(ModelIoError::UnsupportedFormat(_))
    ));
    assert!(matches!(
        import_model(&dir.path("x.fbx")),
        Err(ModelIoError::UnsupportedFormat(_))
    ));
    assert!(matches!(
        import_model(&dir.path("missing.obj")),
        Err(ModelIoError::Io { .. })
    ));
}

#[test]
fn imported_models_become_one_undoable_step_and_save_with_the_project() {
    let dir = TempDir::new("scene");
    let source = sample();
    let path = dir.path("ship.glb");
    export_model(&path, &source).unwrap();
    let model = import_model(&path).unwrap();

    let mut scene = Scene::new();
    let mut history = History::default();
    let before = scene.clone();
    let command = ImportNodes::new(&mut scene, model.roots, model.materials).unwrap();
    let first = command.first_root().unwrap();
    history.execute(&mut scene, command).unwrap();
    assert_eq!(scene.len(), source.len());
    assert!(scene.node(first).is_some());
    let imported = scene.clone();

    assert_eq!(history.undo(&mut scene).unwrap(), Some("scene.import"));
    assert!(
        scene.is_empty() && before.is_empty(),
        "one undo removes the whole model"
    );
    assert_eq!(history.redo(&mut scene).unwrap(), Some("scene.import"));
    assert_eq!(scene, imported, "redo brings back the same ids and meshes");

    // Moving an imported object works, and the scene survives a project round-trip.
    let moved = Transform::from_translation(DVec3::new(0.0, 7.0, 0.0));
    history
        .execute(
            &mut scene,
            SetTransform::from_to(first, Transform::IDENTITY, moved),
        )
        .unwrap();
    let project = dir.path("p.space3d");
    space3d_io::save_project(&project, &scene).unwrap();
    let reloaded = space3d_io::load_project(&project).unwrap();
    assert_eq!(
        space3d_core::scene_to_json(&reloaded).unwrap(),
        space3d_core::scene_to_json(&scene).unwrap()
    );
}

/// Not a test: writes the sample scene in every format into `$SPACE3D_SAMPLE_DIR`, for checking
/// them with other programs (`cargo test -p space3d-io --test models -- --ignored`).
#[test]
#[ignore = "writes files for external tools"]
fn write_samples_for_external_tools() {
    let dir = std::env::var("SPACE3D_SAMPLE_DIR").expect("set SPACE3D_SAMPLE_DIR");
    for file in ["sample.glb", "sample.gltf", "sample.obj"] {
        export_model(&Path::new(&dir).join(file), &sample()).unwrap();
    }
}
