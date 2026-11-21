//! The boolean modifier: a node's mesh combined, live, with another node's mesh (project format
//! 28, ADR-0143).

use glam::DVec3;
use serde_json::{Value, json};
use space3d_core::{
    AddNode, ApplyModifiers, BooleanOp, BooleanParams, History, Modifier, ModifierKind, NodeId,
    NodeKind, PrimitiveKind, ProjectError, Ray, RemoveNode, Scene, SetMesh, SetModifiers,
    SetTransform, SharedMesh, Transform, pick, scene_from_json, scene_to_json,
};
use space3d_mesh::primitives;

fn at(x: f64) -> Transform {
    Transform::from_translation(DVec3::new(x, 0.0, 0.0))
}

fn with(op: BooleanOp, tool: NodeId) -> Modifier {
    Modifier::new(ModifierKind::Boolean(BooleanParams {
        op,
        tool: tool.raw(),
    }))
}

struct World {
    scene: Scene,
    history: History,
}

impl World {
    fn new() -> Self {
        Self {
            scene: Scene::new(),
            history: History::default(),
        }
    }

    /// A cube of edge 2 centred at `x`.
    fn cube(&mut self, name: &str, x: f64) -> NodeId {
        let id = self.scene.allocate_id();
        let command =
            AddNode::new(id, name, NodeKind::Mesh(PrimitiveKind::Cube)).with_transform(at(x));
        self.history.execute(&mut self.scene, command).unwrap();
        id
    }

    fn stack(&mut self, id: NodeId, stack: Vec<Modifier>) -> Result<(), space3d_core::SceneError> {
        self.history
            .execute(&mut self.scene, SetModifiers::new(id, stack))
    }

    fn mv(&mut self, id: NodeId, x: f64) {
        self.history
            .execute(&mut self.scene, SetTransform::new(id, at(x)))
            .unwrap();
    }

    fn volume(&self, id: NodeId) -> f64 {
        self.scene.node(id).unwrap().mesh().unwrap().signed_volume()
    }

    fn mesh_id(&self, id: NodeId) -> u64 {
        self.scene.node(id).unwrap().shared_mesh().unwrap().id()
    }

    fn skipped(&self, id: NodeId) -> Vec<usize> {
        self.scene
            .node(id)
            .unwrap()
            .evaluated
            .as_ref()
            .map(|e| e.skipped.clone())
            .unwrap_or_default()
    }
}

/// A target at the origin and a tool at x = 1 (half of the target is inside it), difference.
fn carved() -> (World, NodeId, NodeId) {
    let mut w = World::new();
    let target = w.cube("Target", 0.0);
    let tool = w.cube("Tool", 1.0);
    w.stack(target, vec![with(BooleanOp::Difference, tool)])
        .unwrap();
    (w, target, tool)
}

#[test]
fn the_stack_shows_the_boolean_with_the_other_object() {
    let (w, target, tool) = carved();
    assert!(
        (w.volume(target) - 4.0).abs() < 1e-9,
        "{}",
        w.volume(target)
    );
    assert!(w.skipped(target).is_empty());
    // The tool is untouched, and the target's own base mesh too.
    assert!((w.volume(tool) - 8.0).abs() < 1e-9);
    let base = w.scene.node(target).unwrap().base_mesh().unwrap();
    assert!((base.signed_volume() - 8.0).abs() < 1e-9);
}

#[test]
fn every_operation_gives_its_volume() {
    let (mut w, target, tool) = carved();
    for (op, expected) in [
        (BooleanOp::Union, 12.0),
        (BooleanOp::Intersection, 4.0),
        (BooleanOp::Difference, 4.0),
    ] {
        w.stack(target, vec![with(op, tool)]).unwrap();
        assert!((w.volume(target) - expected).abs() < 1e-9, "{op:?}");
    }
}

#[test]
fn moving_the_tool_updates_the_result() {
    let (mut w, target, tool) = carved();
    let before = w.mesh_id(target);
    w.mv(tool, 0.0);
    // The tool now covers the whole target: nothing is left, the boolean is skipped.
    assert_eq!(w.skipped(target), [0]);
    w.mv(tool, 1.5);
    assert!(w.skipped(target).is_empty());
    assert!(
        (w.volume(target) - 6.0).abs() < 1e-9,
        "{}",
        w.volume(target)
    );
    assert_ne!(w.mesh_id(target), before);
}

#[test]
fn moving_the_target_moves_the_cut_with_it() {
    let (mut w, target, _tool) = carved();
    // The tool stays at x = 1: the target at x = 1 is now centred on it.
    w.mv(target, 1.0);
    assert_eq!(w.skipped(target), [0], "the tool covers the whole target");
    w.mv(target, -1.0);
    // Target spans -2..0, tool 0..2: they only touch, nothing is carved.
    assert!(
        (w.volume(target) - 8.0).abs() < 1e-6,
        "{}",
        w.volume(target)
    );
}

#[test]
fn editing_the_tool_mesh_updates_the_result() {
    let (mut w, target, tool) = carved();
    let bigger = SharedMesh::new(primitives::cube(4.0).unwrap());
    w.history
        .execute(&mut w.scene, SetMesh::new(tool, bigger))
        .unwrap();
    // The tool now spans -1..3: the whole target is inside it.
    assert_eq!(w.skipped(target), [0]);
}

#[test]
fn an_unrelated_edit_keeps_the_drawn_mesh() {
    let (mut w, target, _tool) = carved();
    let before = w.mesh_id(target);
    let other = w.cube("Other", 20.0);
    w.mv(other, 30.0);
    assert_eq!(w.mesh_id(target), before, "no recompute, no new upload");
}

#[test]
fn undo_and_redo_follow_the_scene() {
    let (mut w, target, tool) = carved();
    w.mv(tool, 1.5);
    assert!((w.volume(target) - 6.0).abs() < 1e-9);
    w.history.undo(&mut w.scene).unwrap();
    assert!(
        (w.volume(target) - 4.0).abs() < 1e-9,
        "{}",
        w.volume(target)
    );
    w.history.redo(&mut w.scene).unwrap();
    assert!((w.volume(target) - 6.0).abs() < 1e-9);
    // Undoing the modifier itself shows the plain cube again.
    w.history.undo(&mut w.scene).unwrap();
    w.history.undo(&mut w.scene).unwrap();
    assert!((w.volume(target) - 8.0).abs() < 1e-9);
    assert!(w.scene.node(target).unwrap().modifiers.is_empty());
}

#[test]
fn a_deleted_tool_skips_the_boolean_and_undo_brings_it_back() {
    let (mut w, target, tool) = carved();
    w.history
        .execute(&mut w.scene, RemoveNode::new(tool))
        .unwrap();
    assert_eq!(w.skipped(target), [0]);
    assert!((w.volume(target) - 8.0).abs() < 1e-9);
    assert_eq!(w.scene.node(target).unwrap().modifiers.len(), 1, "kept");
    w.history.undo(&mut w.scene).unwrap();
    assert!(w.skipped(target).is_empty());
    assert!((w.volume(target) - 4.0).abs() < 1e-9);
}

#[test]
fn a_boolean_is_refused_when_its_tool_cannot_be_used() {
    let mut w = World::new();
    let target = w.cube("Target", 0.0);
    let group = w.scene.allocate_id();
    w.history
        .execute(&mut w.scene, AddNode::new(group, "Group", NodeKind::Group))
        .unwrap();
    // An id that was never added to the scene.
    let ghost = w.scene.allocate_id();
    for tool in [group, target, ghost] {
        let result = w.stack(target, vec![with(BooleanOp::Union, tool)]);
        assert!(result.is_err(), "{tool:?}");
    }
    assert!(w.scene.node(target).unwrap().modifiers.is_empty());
}

#[test]
fn two_objects_cannot_use_each_other() {
    let mut w = World::new();
    let a = w.cube("A", 0.0);
    let b = w.cube("B", 1.0);
    w.stack(a, vec![with(BooleanOp::Union, b)]).unwrap();
    assert!(w.stack(b, vec![with(BooleanOp::Union, a)]).is_err());
    assert!(w.scene.node(b).unwrap().modifiers.is_empty());
}

#[test]
fn a_chain_of_booleans_follows_its_last_tool() {
    let mut w = World::new();
    let a = w.cube("A", 0.0);
    let b = w.cube("B", 3.0);
    let c = w.cube("C", 1.0);
    // C (x in 0..2) only touches B (x in 2..4): B is whole until C moves.
    w.stack(b, vec![with(BooleanOp::Difference, c)]).unwrap();
    w.stack(a, vec![with(BooleanOp::Union, b)]).unwrap();
    assert!((w.volume(a) - 16.0).abs() < 1e-6, "{}", w.volume(a));
    w.mv(c, 3.5);
    // C now spans 2.5..4.5: B keeps only 2..2.5 (volume 2), and A, which unites with B, follows.
    assert!((w.volume(a) - 10.0).abs() < 1e-6, "{}", w.volume(a));
}

#[test]
fn faces_built_by_a_boolean_have_no_base_face() {
    let (w, target, _tool) = carved();
    let node = w.scene.node(target).unwrap();
    let faces = node.mesh().unwrap().face_count() as u32;
    assert!((0..faces).all(|f| node.base_face(f).is_none()));
    let hit = pick(
        &w.scene,
        Ray {
            origin: DVec3::new(-0.5, 10.0, 0.0),
            dir: DVec3::NEG_Y,
        },
    )
    .expect("the carved target is hit");
    assert_eq!(hit.node, target);
    assert!(hit.face.is_none());
}

#[test]
fn applying_bakes_the_result_and_leaves_the_tool() {
    let (mut w, target, tool) = carved();
    w.history
        .execute(&mut w.scene, ApplyModifiers::new(target))
        .unwrap();
    let node = w.scene.node(target).unwrap();
    assert!(node.modifiers.is_empty());
    assert!((node.base_mesh().unwrap().signed_volume() - 4.0).abs() < 1e-9);
    assert!(w.scene.node(tool).is_some());
    // The tool moving no longer changes the target.
    let before = w.mesh_id(target);
    w.mv(tool, 5.0);
    assert_eq!(w.mesh_id(target), before);
    w.history.undo(&mut w.scene).unwrap();
    w.history.undo(&mut w.scene).unwrap();
    assert!(!w.scene.node(target).unwrap().modifiers.is_empty());
}

#[test]
fn a_disabled_boolean_shows_nothing_and_does_not_follow() {
    let (mut w, target, tool) = carved();
    let mut off = with(BooleanOp::Difference, tool);
    off.enabled = false;
    w.stack(target, vec![off]).unwrap();
    assert!((w.volume(target) - 8.0).abs() < 1e-9);
    let before = w.mesh_id(target);
    w.mv(tool, 3.0);
    assert_eq!(w.mesh_id(target), before);
}

#[test]
fn the_project_keeps_the_boolean_and_its_tool() {
    let (w, target, tool) = carved();
    let text = scene_to_json(&w.scene).unwrap();
    let doc: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["version"], space3d_core::PROJECT_VERSION);
    assert!(text.contains(r#""type": "boolean""#) || text.contains(r#""type":"boolean""#));
    let loaded = scene_from_json(&text).unwrap();
    let node = loaded.node(target).unwrap();
    assert_eq!(node.modifiers, w.scene.node(target).unwrap().modifiers);
    assert!(loaded.node(tool).is_some());
    // The result is rebuilt on load, tool included.
    assert!((node.mesh().unwrap().signed_volume() - 4.0).abs() < 1e-9);
    assert!(node.evaluated.as_ref().unwrap().skipped.is_empty());
}

#[test]
fn a_tool_missing_from_the_file_loads_and_is_reported() {
    let (w, target, tool) = carved();
    let mut doc: Value = serde_json::from_str(&scene_to_json(&w.scene).unwrap()).unwrap();
    let nodes = doc["scene"]["nodes"].as_array_mut().unwrap();
    nodes.retain(|n| n["id"] != json!(tool.raw()));
    let loaded = scene_from_json(&doc.to_string()).unwrap();
    let node = loaded.node(target).unwrap();
    assert_eq!(node.modifiers.len(), 1);
    assert_eq!(node.evaluated.as_ref().unwrap().skipped, [0]);
}

#[test]
fn an_unknown_operation_is_refused() {
    let (w, _target, _tool) = carved();
    let text = scene_to_json(&w.scene)
        .unwrap()
        .replace("\"difference\"", "\"xor\"");
    assert!(matches!(
        scene_from_json(&text),
        Err(ProjectError::Invalid(why)) if why.contains("xor")
    ));
}

#[test]
fn a_version_27_file_still_loads() {
    let (w, _target, _tool) = carved();
    let mut doc: Value = serde_json::from_str(&scene_to_json(&w.scene).unwrap()).unwrap();
    for node in doc["scene"]["nodes"].as_array_mut().unwrap() {
        node.as_object_mut().unwrap().remove("modifiers");
    }
    doc["version"] = json!(27);
    let loaded = scene_from_json(&doc.to_string()).unwrap();
    assert_eq!(loaded.len(), 2);
}

#[test]
fn a_disabled_boolean_does_not_make_a_cycle() {
    let mut w = World::new();
    let a = w.cube("A", 0.0);
    let b = w.cube("B", 1.0);
    w.stack(a, vec![with(BooleanOp::Union, b)]).unwrap();
    let mut back = with(BooleanOp::Union, a);
    back.enabled = false;
    // B reads A only through a switched-off modifier: no cycle, so it is accepted...
    w.stack(b, vec![back]).unwrap();
    assert!(w.skipped(a).is_empty(), "A still shows its boolean");
    assert!((w.volume(a) - 12.0).abs() < 1e-9, "{}", w.volume(a));
    // ...and switching it on is then refused.
    assert!(w.stack(b, vec![with(BooleanOp::Union, a)]).is_err());
}
