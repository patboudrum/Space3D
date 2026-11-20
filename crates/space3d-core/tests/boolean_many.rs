//! A boolean with several tools at once: chained over the tools, one undo step (ADR-0148).

use glam::DVec3;
use space3d_core::{
    AddNode, BooleanControl, BooleanError, BooleanJob, BooleanNodes, BooleanOp, BooleanRefusal,
    History, MeshError, NodeId, NodeKind, PrimitiveKind, Scene, SceneError, SetTransform,
    Transform,
};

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

    /// A cube of side 2 (volume 8) centred on `x`.
    fn cube(&mut self, x: f64) -> NodeId {
        let id = self.scene.allocate_id();
        let at = Transform::from_translation(DVec3::new(x, 0.0, 0.0));
        let command =
            AddNode::new(id, "Cube", NodeKind::Mesh(PrimitiveKind::Cube)).with_transform(at);
        self.history.execute(&mut self.scene, command).unwrap();
        id
    }

    fn volume(&self, id: NodeId) -> f64 {
        self.scene.node(id).unwrap().mesh().unwrap().signed_volume()
    }

    fn run(&mut self, target: NodeId, tools: &[NodeId], op: BooleanOp) -> Result<(), SceneError> {
        let command = BooleanNodes::many(target, tools.to_vec(), op);
        self.history.execute(&mut self.scene, command)
    }
}

/// A target at 0 (x in -1..1) with a cube at 1.5 and one at -1.5: each overlaps it on a slab 0.5
/// wide (volume 2) and they do not touch each other.
fn two_sides() -> (World, NodeId, NodeId, NodeId) {
    let mut w = World::new();
    let target = w.cube(0.0);
    let (right, left) = (w.cube(1.5), w.cube(-1.5));
    (w, target, right, left)
}

#[test]
fn a_difference_removes_every_tool_and_undo_puts_them_back() {
    let (mut w, target, right, left) = two_sides();
    let (nodes, steps) = (w.scene.walk().len(), w.history.undo_len());
    let order: Vec<_> = w.scene.children(None).to_vec();
    let (before_right, before_left) = (
        w.scene.node(right).unwrap().clone(),
        w.scene.node(left).unwrap().clone(),
    );

    w.run(target, &[right, left], BooleanOp::Difference)
        .unwrap();
    assert!((w.volume(target) - 4.0).abs() < 1e-9, "8 - 2 - 2");
    assert!(w.scene.node(right).is_none() && w.scene.node(left).is_none());
    assert_eq!(
        w.history.undo_len(),
        steps + 1,
        "one undo step for both tools"
    );

    assert_eq!(w.history.undo(&mut w.scene).unwrap(), Some("scene.boolean"));
    assert!((w.volume(target) - 8.0).abs() < 1e-9);
    assert_eq!(w.scene.walk().len(), nodes, "both tools are back");
    assert_eq!(w.scene.children(None), order, "in their old places");
    assert_eq!(*w.scene.node(right).unwrap(), before_right);
    assert_eq!(*w.scene.node(left).unwrap(), before_left);

    w.history.redo(&mut w.scene).unwrap();
    assert!((w.volume(target) - 4.0).abs() < 1e-9);
    assert!(w.scene.node(right).is_none() && w.scene.node(left).is_none());
}

#[test]
fn a_union_and_an_intersection_chain_over_the_tools() {
    let (mut w, target, right, left) = two_sides();
    w.run(target, &[right, left], BooleanOp::Union).unwrap();
    assert!((w.volume(target) - 20.0).abs() < 1e-9, "8 + 6 + 6");

    // Cubes at +-0.5 cover x in -0.5..1.5 and -1.5..0.5: only -0.5..0.5 is in all three.
    let mut w = World::new();
    let target = w.cube(0.0);
    let (right, left) = (w.cube(0.5), w.cube(-0.5));
    w.run(target, &[right, left], BooleanOp::Intersection)
        .unwrap();
    assert!((w.volume(target) - 4.0).abs() < 1e-9);
}

#[test]
fn several_tools_give_what_the_same_booleans_one_after_the_other_give() {
    let (mut w, target, right, left) = two_sides();
    let (mut one_by_one, t2, r2, l2) = two_sides();
    one_by_one.run(t2, &[r2], BooleanOp::Difference).unwrap();
    one_by_one.run(t2, &[l2], BooleanOp::Difference).unwrap();
    w.run(target, &[right, left], BooleanOp::Difference)
        .unwrap();
    let (a, b) = (
        w.scene.node(target).unwrap().mesh().unwrap(),
        one_by_one.scene.node(t2).unwrap().mesh().unwrap(),
    );
    assert_eq!(a.face_count(), b.face_count());
    assert!((a.signed_volume() - b.signed_volume()).abs() < 1e-9);
}

#[test]
fn kept_tools_stay_untouched() {
    let (mut w, target, right, left) = two_sides();
    let (nodes, steps) = (w.scene.walk().len(), w.history.undo_len());
    let tools = (
        w.scene.node(right).unwrap().clone(),
        w.scene.node(left).unwrap().clone(),
    );
    let command =
        BooleanNodes::many(target, vec![right, left], BooleanOp::Difference).keeping_tool(true);
    w.history.execute(&mut w.scene, command).unwrap();
    assert!((w.volume(target) - 4.0).abs() < 1e-9);
    assert_eq!(w.scene.walk().len(), nodes);
    assert_eq!(*w.scene.node(right).unwrap(), tools.0);
    assert_eq!(*w.scene.node(left).unwrap(), tools.1);
    w.history.undo(&mut w.scene).unwrap();
    assert_eq!(w.history.undo_len(), steps);
    assert!((w.volume(target) - 8.0).abs() < 1e-9);
}

#[test]
fn a_tool_with_children_refuses_the_whole_operation() {
    let (mut w, target, right, left) = two_sides();
    let child = w.scene.allocate_id();
    w.history
        .execute(
            &mut w.scene,
            AddNode::new(child, "Child", NodeKind::Group).under(Some(left)),
        )
        .unwrap();
    let (nodes, steps) = (w.scene.walk().len(), w.history.undo_len());
    let result = w.run(target, &[right, left], BooleanOp::Difference);
    assert_eq!(
        result,
        Err(SceneError::Boolean(BooleanRefusal::ToolHasChildren))
    );
    // The first tool, which could have been deleted, is still there: nothing happened.
    assert!(w.scene.node(right).is_some());
    assert_eq!(w.scene.walk().len(), nodes);
    assert_eq!(w.history.undo_len(), steps);
    assert!((w.volume(target) - 8.0).abs() < 1e-9);
}

#[test]
fn a_bad_list_of_tools_is_refused() {
    let (mut w, target, right, _) = two_sides();
    let group = w.scene.allocate_id();
    w.history
        .execute(&mut w.scene, AddNode::new(group, "Group", NodeKind::Group))
        .unwrap();
    let op = BooleanOp::Union;
    let job = |tools: &[NodeId]| BooleanJob::with_tools(&w.scene, target, tools, op);
    let refusal = |r| Some(SceneError::Boolean(r));
    assert_eq!(job(&[]).err(), refusal(BooleanRefusal::NeedsTool));
    assert_eq!(
        job(&[right, target]).err(),
        refusal(BooleanRefusal::SameObject)
    );
    assert_eq!(
        job(&[right, right]).err(),
        refusal(BooleanRefusal::DuplicateTool)
    );
    assert!(matches!(job(&[right, group]), Err(SceneError::NotAMesh(_))));
    assert!(w.run(target, &[], op).is_err());
    assert!(w.run(target, &[right, right], op).is_err());
    assert!(w.scene.node(right).is_some(), "refused, nothing deleted");
}

#[test]
fn an_engine_failure_keeps_its_reason_as_a_variant() {
    // The tool covers the target: nothing is left. The reason is data, not a sentence.
    let mut w = World::new();
    let (target, tool) = (w.cube(0.0), w.cube(0.0));
    let result = w.run(target, &[tool], BooleanOp::Difference);
    assert_eq!(
        result,
        Err(SceneError::Mesh(MeshError::Boolean(
            BooleanError::EmptyResult
        )))
    );
    assert!(w.scene.node(tool).is_some(), "refused, nothing deleted");
}

#[test]
fn a_precomputed_result_is_refused_when_any_tool_moved() {
    let (mut w, target, right, left) = two_sides();
    let tools = vec![right, left];
    let job = BooleanJob::with_tools(&w.scene, target, &tools, BooleanOp::Difference).unwrap();
    let mesh = job.run(None).unwrap();

    // The second tool moves while the first is untouched: the result is stale.
    let moved = SetTransform::new(
        left,
        Transform::from_translation(DVec3::new(-1.0, 0.0, 0.0)),
    );
    w.history.execute(&mut w.scene, moved).unwrap();
    let stale = BooleanJob::with_tools(&w.scene, target, &tools, BooleanOp::Difference).unwrap();
    assert!(!job.same_inputs(&stale));
    let command = BooleanNodes::many_with_result(target, tools.clone(), job.clone(), mesh.clone());
    assert!(w.history.execute(&mut w.scene, command).is_err());
    assert!(w.scene.node(left).is_some() && w.scene.node(right).is_some());

    // Moved back (undo), the same result is valid again.
    w.history.undo(&mut w.scene).unwrap();
    let command = BooleanNodes::many_with_result(target, tools.clone(), job.clone(), mesh);
    w.history.execute(&mut w.scene, command).unwrap();
    assert!((w.volume(target) - 4.0).abs() < 1e-9);
    assert!(w.scene.node(left).is_none() && w.scene.node(right).is_none());
}

#[test]
fn the_progress_covers_the_whole_chain_and_a_stop_leaves_the_scene_alone() {
    let (w, target, right, left) = two_sides();
    let job = BooleanJob::with_tools(&w.scene, target, &[right, left], BooleanOp::Union).unwrap();
    let control = BooleanControl::new();
    job.run(Some(&control)).unwrap();
    assert_eq!(control.progress(), 1.0);

    let stopped = BooleanControl::new();
    stopped.cancel();
    assert_eq!(job.run(Some(&stopped)).unwrap_err(), MeshError::Cancelled);
    assert!((w.volume(target) - 8.0).abs() < 1e-9);
    assert!(w.scene.node(right).is_some() && w.scene.node(left).is_some());
}
