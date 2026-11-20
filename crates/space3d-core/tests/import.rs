//! Adding imported models: one undo step, ids, hierarchy, limits.

use glam::DVec3;
use space3d_core::{
    History, ImportNodes, ImportedNode, MAX_IMPORTED_NODES, NodeKind, PrimitiveKind, Scene,
    SceneError, Transform,
};

fn node(name: &str, mesh: bool, children: Vec<ImportedNode>) -> ImportedNode {
    ImportedNode {
        name: name.into(),
        transform: Transform::from_translation(DVec3::new(1.0, 0.0, 0.0)),
        mesh: mesh.then(|| PrimitiveKind::Cube.mesh().clone()),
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
    let command = ImportNodes::new(&mut scene, roots).unwrap();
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
    let err = ImportNodes::new(&mut scene, flat).unwrap_err();
    assert_eq!(
        err,
        SceneError::TooManyNodes {
            count: MAX_IMPORTED_NODES + 1,
            limit: MAX_IMPORTED_NODES
        }
    );
    assert!(scene.is_empty());
}
