//! Adding imported models: one undo step, ids, hierarchy, limits.

use glam::DVec3;
use space3d_core::{
    AddMaterial, History, ImportNodes, ImportedNode, MAX_IMPORTED_NODES, MAX_MATERIALS, Material,
    NodeKind, PrimitiveKind, Scene, SceneError, Transform,
};

fn node(name: &str, mesh: bool, children: Vec<ImportedNode>) -> ImportedNode {
    ImportedNode {
        name: name.into(),
        transform: Transform::from_translation(DVec3::new(1.0, 0.0, 0.0)),
        mesh: mesh.then(|| std::sync::Arc::new(PrimitiveKind::Cube.mesh().clone())),
        material: None,
        face_materials: Vec::new(),
        light: None,
        children,
    }
}

#[test]
fn trees_keep_their_shape_and_undo_as_one_step() {
    let mut scene = Scene::new();
    let mut history = History::default();
    let existing = scene.allocate_id();
    let roots = vec![
        node(
            "a",
            true,
            vec![node("a1", true, vec![]), node("a2", false, vec![])],
        ),
        node("b", false, vec![]),
    ];
    let command = ImportNodes::new(&mut scene, roots, vec![]).unwrap();
    let ids = command.roots();
    history.execute(&mut scene, command).unwrap();

    assert_eq!(scene.len(), 4);
    assert_eq!(
        scene.children(None),
        ids,
        "imported roots go to the top level, in order"
    );
    assert!(!ids.contains(&existing), "ids are fresh");
    let a = scene.node(ids[0]).unwrap();
    assert_eq!(a.name, "a");
    assert_eq!(a.kind, NodeKind::Mesh(PrimitiveKind::Cube));
    assert!(a.edited.is_some(), "imported geometry is an edited mesh");
    assert_eq!(a.children.len(), 2);
    let a2 = scene.node(a.children[1]).unwrap();
    assert_eq!((a2.kind, a2.parent), (NodeKind::Group, Some(ids[0])));
    assert_eq!(a2.transform.translation.x, 1.0);

    assert_eq!(history.undo(&mut scene).unwrap(), Some("scene.import"));
    assert!(scene.is_empty());
    history.redo(&mut scene).unwrap();
    assert_eq!(scene.len(), 4);
    assert_eq!(history.undo_len(), 1);
}

#[test]
fn an_import_that_is_too_big_is_refused_without_trace() {
    let mut scene = Scene::new();
    let flat = (0..=MAX_IMPORTED_NODES)
        .map(|_| node("n", false, vec![]))
        .collect();
    let err = ImportNodes::new(&mut scene, flat, vec![]).unwrap_err();
    assert_eq!(
        err,
        SceneError::TooManyNodes {
            count: MAX_IMPORTED_NODES + 1,
            limit: MAX_IMPORTED_NODES
        }
    );
    assert!(scene.is_empty());
}

fn painted(material: Option<usize>, faces: Vec<(u32, usize)>) -> ImportedNode {
    ImportedNode {
        material,
        face_materials: faces,
        ..node("m", true, vec![])
    }
}

#[test]
fn imported_materials_get_fresh_ids_and_follow_undo_and_redo() {
    let mut scene = Scene::new();
    let mut history = History::default();
    let kept = scene.allocate_material_id();
    history
        .execute(&mut scene, AddMaterial::new(kept, Material::new("mine")))
        .unwrap();
    let materials = vec![Material::new("a"), Material::new("b")];
    // Position 1 for the object, faces 0 and 3 on position 0; a face and a position that do not
    // exist are ignored.
    let root = painted(Some(1), vec![(0, 0), (3, 0), (99, 0), (1, 7)]);
    let command = ImportNodes::new(&mut scene, vec![root], materials).unwrap();
    let id = command.first_root().unwrap();
    history.execute(&mut scene, command).unwrap();

    assert_eq!(scene.material_count(), 3);
    let node = scene.node(id).unwrap();
    let name = |m| scene.material(m).unwrap().name.as_str();
    assert_eq!(name(node.material.unwrap()), "b");
    assert_eq!(
        node.face_materials.keys().copied().collect::<Vec<_>>(),
        [0, 3]
    );
    assert!(node.face_materials.values().all(|&m| name(m) == "a"));
    assert!(node.material != Some(kept) && !node.face_materials.values().any(|&m| m == kept));
    let imported = scene.clone();

    history.undo(&mut scene).unwrap();
    assert_eq!(
        scene.material_count(),
        1,
        "only the imported materials leave"
    );
    assert!(scene.material(kept).is_some());
    history.redo(&mut scene).unwrap();
    assert_eq!(scene, imported, "same ids on redo");
    let next = scene.allocate_material_id();
    assert!(next.raw() > imported.materials().map(|(m, _)| m.raw()).max().unwrap());
}

#[test]
fn bad_or_too_many_imported_materials_are_refused_without_trace() {
    let mut scene = Scene::new();
    let mut bad = Material::new("bad");
    bad.metallic = 3.0;
    let err = ImportNodes::new(&mut scene, vec![painted(Some(0), vec![])], vec![bad]).unwrap_err();
    assert!(matches!(err, SceneError::InvalidMaterial(_)), "{err:?}");

    let many = vec![Material::new("m"); MAX_MATERIALS + 1];
    let err = ImportNodes::new(&mut scene, vec![painted(None, vec![])], many).unwrap_err();
    assert!(matches!(err, SceneError::InvalidMaterial(_)), "{err:?}");
    assert!(scene.is_empty() && scene.material_count() == 0);
    assert_eq!(scene.allocate_material_id().raw(), 0, "no id was consumed");

    let exactly = vec![Material::new("m"); MAX_MATERIALS];
    assert!(ImportNodes::new(&mut scene, vec![painted(None, vec![])], exactly).is_ok());
}
