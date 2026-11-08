//! Undo / redo behaviour of the scene commands, through the public API only.

use glam::{DQuat, DVec3};
use space3d_core::{
    AddNode, Command, History, NodeId, NodeKind, PrimitiveKind, RemoveNode, RenameNode,
    ReparentNode, Scene, SceneError, SetTransform, Transform,
};

fn add(scene: &mut Scene, history: &mut History, name: &str, parent: Option<NodeId>) -> NodeId {
    let id = scene.allocate_id();
    history
        .execute(scene, AddNode::new(id, name, NodeKind::Group).under(parent))
        .expect("add node");
    id
}

fn names(scene: &Scene) -> Vec<(String, usize)> {
    scene
        .walk()
        .into_iter()
        .map(|(id, depth)| (scene.node(id).unwrap().name.clone(), depth))
        .collect()
}

/// root -> [a -> [a1, a2], b]
fn sample() -> (Scene, History, [NodeId; 4]) {
    let mut scene = Scene::new();
    let mut history = History::default();
    let root = add(&mut scene, &mut history, "root", None);
    let a = add(&mut scene, &mut history, "a", Some(root));
    let a1 = add(&mut scene, &mut history, "a1", Some(a));
    add(&mut scene, &mut history, "a2", Some(a));
    let b = add(&mut scene, &mut history, "b", Some(root));
    (scene, history, [root, a, a1, b])
}

#[test]
fn add_undo_redo_round_trip() {
    let mut scene = Scene::new();
    let mut history = History::default();
    let id = add(&mut scene, &mut history, "cube", None);
    assert!(scene.contains(id));

    assert_eq!(history.undo(&mut scene), Ok(Some("scene.add_node")));
    assert!(scene.is_empty());
    assert_eq!(history.redo(&mut scene), Ok(Some("scene.add_node")));
    assert!(scene.contains(id), "redo must recreate the same id");
    assert_eq!(history.undo(&mut scene), Ok(Some("scene.add_node")));
    assert_eq!(history.undo(&mut scene), Ok(None), "nothing left to undo");
}

#[test]
fn remove_restores_subtree_position_and_ids() {
    let (mut scene, mut history, [_, a, a1, _]) = sample();
    let before = scene.clone();
    history.execute(&mut scene, RemoveNode::new(a)).unwrap();
    assert!(!scene.contains(a) && !scene.contains(a1));
    assert_eq!(names(&scene), [("root".into(), 0), ("b".into(), 1)]);

    history.undo(&mut scene).unwrap();
    assert_eq!(scene, before, "undo must restore the exact scene");
    history.redo(&mut scene).unwrap();
    assert!(!scene.contains(a1));
}

#[test]
fn new_command_clears_redo_stack() {
    let (mut scene, mut history, [root, ..]) = sample();
    history.undo(&mut scene).unwrap();
    assert_eq!(history.redo_len(), 1);
    history
        .execute(&mut scene, RenameNode::new(root, "renamed"))
        .unwrap();
    assert_eq!(history.redo_len(), 0);
    assert_eq!(history.redo(&mut scene), Ok(None));
}

#[test]
fn rename_and_transform_undo() {
    let (mut scene, mut history, [root, ..]) = sample();
    let moved = Transform {
        translation: DVec3::new(1.0, 2.0, 3.0),
        rotation: DQuat::from_rotation_y(0.5),
        scale: DVec3::splat(2.0),
    };
    history
        .execute(&mut scene, RenameNode::new(root, "ship"))
        .unwrap();
    history
        .execute(&mut scene, SetTransform::new(root, moved))
        .unwrap();
    assert_eq!(scene.node(root).unwrap().transform, moved);

    history.undo(&mut scene).unwrap();
    assert_eq!(scene.node(root).unwrap().transform, Transform::IDENTITY);
    history.undo(&mut scene).unwrap();
    assert_eq!(scene.node(root).unwrap().name, "root");
    history.redo(&mut scene).unwrap();
    history.redo(&mut scene).unwrap();
    assert_eq!(scene.node(root).unwrap().name, "ship");
    assert_eq!(scene.node(root).unwrap().transform, moved);
}

#[test]
fn reparent_undo_restores_order() {
    let (mut scene, mut history, [root, a, _, b]) = sample();
    let before = scene.clone();
    history
        .execute(&mut scene, ReparentNode::at(b, Some(a), 0))
        .unwrap();
    assert_eq!(scene.node(b).unwrap().parent, Some(a));
    assert_eq!(scene.children(Some(a))[0], b);
    assert_eq!(scene.children(Some(root)), [a]);

    history.undo(&mut scene).unwrap();
    assert_eq!(scene, before);
    // Moving to the root level and back.
    history
        .execute(&mut scene, ReparentNode::new(a, None))
        .unwrap();
    assert_eq!(scene.children(None), [root, a]);
    history.undo(&mut scene).unwrap();
    assert_eq!(scene, before);
}

#[test]
fn reparent_below_itself_is_rejected_and_not_recorded() {
    let (mut scene, mut history, [root, a, a1, _]) = sample();
    let before = scene.clone();
    let depth = history.undo_len();
    for target in [a1, a] {
        let err = history
            .execute(&mut scene, ReparentNode::new(a, Some(target)))
            .unwrap_err();
        assert_eq!(err, SceneError::Cycle(a));
    }
    assert!(matches!(
        history.execute(&mut scene, ReparentNode::new(root, Some(a1))),
        Err(SceneError::Cycle(_))
    ));
    assert_eq!(scene, before, "failed commands must not change the scene");
    assert_eq!(
        history.undo_len(),
        depth,
        "failed commands must not be recorded"
    );
}

#[test]
fn failing_command_keeps_redo_stack() {
    let (mut scene, mut history, [root, ..]) = sample();
    history.undo(&mut scene).unwrap();
    let ghost = scene.allocate_id();
    assert_eq!(
        history.execute(&mut scene, RemoveNode::new(ghost)),
        Err(SceneError::NotFound(ghost))
    );
    assert_eq!(history.redo_len(), 1);
    assert!(scene.contains(root));
}

#[test]
fn undo_everything_then_redo_everything() {
    let (mut scene, mut history, [root, ..]) = sample();
    history
        .execute(&mut scene, RenameNode::new(root, "x"))
        .unwrap();
    let final_state = scene.clone();
    while history.undo(&mut scene).unwrap().is_some() {}
    assert!(scene.is_empty());
    while history.redo(&mut scene).unwrap().is_some() {}
    assert_eq!(scene, final_state);
}

#[test]
fn history_depth_is_bounded() {
    let mut scene = Scene::new();
    let mut history = History::with_max_depth(3);
    for i in 0..10 {
        add(&mut scene, &mut history, &format!("n{i}"), None);
    }
    assert_eq!(history.undo_len(), 3);
    while history.undo(&mut scene).unwrap().is_some() {}
    assert_eq!(scene.len(), 7, "only the last 3 edits can be undone");
}

#[test]
fn same_edits_give_same_scene() {
    let (s1, _, _) = sample();
    let (s2, _, _) = sample();
    assert_eq!(s1, s2);
    assert_eq!(s1.walk(), s2.walk());
}

#[test]
fn world_matrix_composes_parent_transforms() {
    let mut scene = Scene::new();
    let mut history = History::default();
    let parent = scene.allocate_id();
    let child = scene.allocate_id();
    let at = |x: f64| Transform::from_translation(DVec3::new(x, 0.0, 0.0));
    history
        .execute(
            &mut scene,
            AddNode::new(parent, "p", NodeKind::Group).with_transform(at(10.0)),
        )
        .unwrap();
    history
        .execute(
            &mut scene,
            AddNode::new(child, "c", NodeKind::Mesh(PrimitiveKind::Cube))
                .under(Some(parent))
                .with_transform(at(5.0)),
        )
        .unwrap();
    let world = scene.world_matrix(child).unwrap();
    assert_eq!(
        world.transform_point3(DVec3::ZERO),
        DVec3::new(15.0, 0.0, 0.0)
    );
}

#[test]
fn command_trait_objects_are_send() {
    fn assert_send<T: Send>() {}
    assert_send::<Box<dyn Command>>();
    assert_send::<History>();
}
