//! Booleans of modifier stacks computed by a worker (ADR-0144): the scene leaves them out, keeps
//! the previous result on display, hands out snapshots and refuses results that went stale.

use glam::DVec3;
use space3d_core::{
    AddNode, BooleanOp, BooleanParams, History, Modifier, ModifierKind, NodeId, NodeKind,
    PrimitiveKind, RemoveNode, Scene, SceneError, SetModifiers, SetTransform, StackJob, Transform,
};
use space3d_mesh::{BooleanControl, MeshError};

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
    /// A scene whose booleans are computed by workers.
    fn new() -> Self {
        let mut scene = Scene::new();
        scene.set_deferred_booleans(true);
        Self {
            scene,
            history: History::default(),
        }
    }

    /// A cube of edge 2 centred at `x`.
    fn cube(&mut self, x: f64) -> NodeId {
        let id = self.scene.allocate_id();
        let command =
            AddNode::new(id, "Cube", NodeKind::Mesh(PrimitiveKind::Cube)).with_transform(at(x));
        self.history.execute(&mut self.scene, command).unwrap();
        id
    }

    fn stack(&mut self, id: NodeId, stack: Vec<Modifier>) -> Result<(), SceneError> {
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

    /// Plays the worker until nothing is out of date; returns the nodes computed, in order.
    fn settle(&mut self) -> Vec<NodeId> {
        let mut done = Vec::new();
        while let Some(job) = self.scene.next_stack_job() {
            let evaluation = job.run(None).unwrap();
            assert!(self.scene.apply_stack_result(&job, evaluation).is_some());
            done.push(job.node());
            assert!(done.len() < 20, "the jobs never end");
        }
        done
    }
}

/// A target at the origin and a tool at x = 1, difference; not computed yet.
fn carved() -> (World, NodeId, NodeId) {
    let mut w = World::new();
    let (target, tool) = (w.cube(0.0), w.cube(1.0));
    w.stack(target, vec![with(BooleanOp::Difference, tool)])
        .unwrap();
    (w, target, tool)
}

#[test]
fn the_scene_does_not_compute_the_boolean_itself() {
    let (mut w, target, _) = carved();
    // Nothing was computed: the cube is shown whole, with no "skipped" mark, and a job waits.
    assert!((w.volume(target) - 8.0).abs() < 1e-9);
    assert!(
        w.scene
            .node(target)
            .unwrap()
            .evaluated
            .as_ref()
            .unwrap()
            .skipped
            .is_empty()
    );
    let job = w.scene.next_stack_job().expect("an out-of-date stack");
    assert_eq!(job.node(), target);
    assert_eq!(w.settle(), vec![target]);
    assert!((w.volume(target) - 4.0).abs() < 1e-9);
    // Up to date: no more work, and the shown mesh keeps its identity.
    let shown = w.mesh_id(target);
    assert!(w.scene.next_stack_job().is_none());
    assert_eq!(w.mesh_id(target), shown);
}

#[test]
fn the_result_equals_the_synchronous_one() {
    let (mut w, target, tool) = carved();
    w.settle();
    let mut sync = Scene::new();
    let mut history = History::default();
    let ids = [(0.0, "a"), (1.0, "b")].map(|(x, name)| {
        let id = sync.allocate_id();
        let command =
            AddNode::new(id, name, NodeKind::Mesh(PrimitiveKind::Cube)).with_transform(at(x));
        history.execute(&mut sync, command).unwrap();
        id
    });
    history
        .execute(
            &mut sync,
            SetModifiers::new(ids[0], vec![with(BooleanOp::Difference, ids[1])]),
        )
        .unwrap();
    let (a, b) = (sync.node(ids[0]).unwrap(), w.scene.node(target).unwrap());
    assert_eq!(a.mesh().unwrap(), b.mesh().unwrap());
    assert_eq!(tool, ids[1]);
}

#[test]
fn the_previous_result_stays_on_display_while_the_tool_moves() {
    let (mut w, target, tool) = carved();
    w.settle();
    let shown = w.mesh_id(target);
    w.mv(tool, 3.0);
    // Not recomputed by the command, still showing the old carving.
    assert_eq!(w.mesh_id(target), shown);
    assert!((w.volume(target) - 4.0).abs() < 1e-9);
    assert_eq!(w.settle(), vec![target]);
    // The tool no longer touches the target: the cube is whole again.
    assert!((w.volume(target) - 8.0).abs() < 1e-9);
    assert_ne!(w.mesh_id(target), shown);
}

#[test]
fn an_edit_made_meanwhile_refuses_the_result() {
    let (mut w, target, tool) = carved();
    let job = w.scene.next_stack_job().unwrap();
    let evaluation = job.run(None).unwrap();
    assert!(w.scene.stack_job_current(&job));
    w.mv(tool, 0.5);
    assert!(!w.scene.stack_job_current(&job));
    let before = w.mesh_id(target);
    assert!(w.scene.apply_stack_result(&job, evaluation).is_none());
    assert_eq!(w.mesh_id(target), before, "the stale result was installed");
    // The new state is computed from the new snapshot.
    w.settle();
    assert!(
        (w.volume(target) - 2.0).abs() < 1e-9,
        "{}",
        w.volume(target)
    );
}

#[test]
fn a_changed_stack_or_a_removed_node_refuses_the_result() {
    let (mut w, target, tool) = carved();
    let job = w.scene.next_stack_job().unwrap();
    let evaluation = job.run(None).unwrap();
    w.stack(target, vec![with(BooleanOp::Union, tool)]).unwrap();
    assert!(
        w.scene
            .apply_stack_result(&job, evaluation.clone())
            .is_none()
    );
    w.settle();
    assert!((w.volume(target) - 12.0).abs() < 1e-9);
    // Undo restores the stack: stale again, and the old result is not what is shown.
    w.history.undo(&mut w.scene).unwrap();
    assert!(w.scene.next_stack_job().is_some());
    let job = w.scene.next_stack_job().unwrap();
    w.history.undo(&mut w.scene).unwrap();
    w.history.undo(&mut w.scene).unwrap();
    w.history.undo(&mut w.scene).unwrap();
    assert!(!w.scene.contains(target));
    assert!(w.scene.apply_stack_result(&job, evaluation).is_none());
}

#[test]
fn a_chain_is_computed_tool_first() {
    let mut w = World::new();
    let (a, b, c) = (w.cube(0.0), w.cube(1.0), w.cube(2.0));
    w.stack(b, vec![with(BooleanOp::Union, c)]).unwrap();
    w.stack(a, vec![with(BooleanOp::Difference, b)]).unwrap();
    assert_eq!(w.settle(), vec![b, a]);
    // a - (b + c): b + c spans x in 0..=3, a spans -1..=1 -> 1 * 2 * 2 = 4 left out of 8.
    assert!((w.volume(a) - 4.0).abs() < 1e-9, "{}", w.volume(a));
    // Moving c changes b, then a.
    w.mv(c, 10.0);
    assert_eq!(w.settle(), vec![b, a]);
    // b + c is now two separate cubes; a only loses its overlap with b.
    assert!((w.volume(a) - 4.0).abs() < 1e-9, "{}", w.volume(a));
}

#[test]
fn the_unusable_tools_are_still_refused() {
    let mut w = World::new();
    let target = w.cube(0.0);
    let other = w.cube(1.0);
    assert!(
        w.stack(target, vec![with(BooleanOp::Union, target)])
            .is_err()
    );
    w.stack(target, vec![with(BooleanOp::Union, other)])
        .unwrap();
    // A cycle is refused too.
    assert!(
        w.stack(other, vec![with(BooleanOp::Union, target)])
            .is_err()
    );
    // A removed tool: the boolean is skipped, which the worker finds out at once.
    w.settle();
    w.history
        .execute(&mut w.scene, RemoveNode::new(other))
        .unwrap();
    assert_eq!(w.settle(), vec![target]);
    let node = w.scene.node(target).unwrap();
    assert_eq!(node.evaluated.as_ref().unwrap().skipped, vec![0]);
    assert!((w.volume(target) - 8.0).abs() < 1e-9);
}

#[test]
fn an_empty_result_is_reported_and_leaves_the_cube() {
    let mut w = World::new();
    let (target, tool) = (w.cube(0.0), w.cube(0.0));
    // The tool swallows the target: nothing is left.
    w.stack(target, vec![with(BooleanOp::Difference, tool)])
        .unwrap();
    let job = w.scene.next_stack_job().unwrap();
    let skipped = w
        .scene
        .apply_stack_result(&job, job.run(None).unwrap())
        .expect("installed");
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0].0, 0);
    assert!(w.scene.next_stack_job().is_none());
    assert!((w.volume(target) - 8.0).abs() < 1e-9);
}

#[test]
fn a_cancelled_run_builds_nothing() {
    let (w, _, _) = carved();
    let job: StackJob = w.scene.next_stack_job().unwrap();
    let control = BooleanControl::new();
    control.cancel();
    assert_eq!(job.run(Some(&control)), Err(MeshError::Cancelled));
}

#[test]
fn the_default_scene_still_computes_at_once() {
    let mut scene = Scene::new();
    let mut history = History::default();
    let ids = [0.0, 1.0].map(|x| {
        let id = scene.allocate_id();
        let command =
            AddNode::new(id, "c", NodeKind::Mesh(PrimitiveKind::Cube)).with_transform(at(x));
        history.execute(&mut scene, command).unwrap();
        id
    });
    history
        .execute(
            &mut scene,
            SetModifiers::new(ids[0], vec![with(BooleanOp::Difference, ids[1])]),
        )
        .unwrap();
    assert!(!scene.deferred_booleans());
    assert!(scene.next_stack_job().is_none());
    assert!((scene.node(ids[0]).unwrap().mesh().unwrap().signed_volume() - 4.0).abs() < 1e-9);
}

#[test]
fn a_stack_being_edited_is_computed_from_a_snapshot_and_touches_nothing() {
    let mut w = World::new();
    let (a, b) = (w.cube(0.0), w.cube(1.0));
    let base = w.scene.node(a).unwrap().base_shared_mesh().unwrap().clone();
    let stack = vec![with(BooleanOp::Difference, b)];
    let job = w.scene.preview_stack_job(a, &base, &stack);
    let evaluation = job.run(None).unwrap();
    assert!((evaluation.mesh.signed_volume() - 4.0).abs() < 1e-9);
    assert!((job.evaluated(evaluation).mesh.signed_volume() - 4.0).abs() < 1e-9);
    // The scene holds no stack and no result for it.
    assert!(w.scene.node(a).unwrap().modifiers.is_empty());
    assert!((w.volume(a) - 8.0).abs() < 1e-9);
    // Without its boolean the stack shows the base.
    let quick = w.scene.evaluate_without_booleans(base.mesh(), &stack);
    assert!((quick.mesh.signed_volume() - 8.0).abs() < 1e-9);
}

#[test]
fn snapshots_compare_by_what_they_read() {
    let mut w = World::new();
    let (a, b) = (w.cube(0.0), w.cube(1.0));
    let base = w.scene.node(a).unwrap().base_shared_mesh().unwrap().clone();
    let stack = vec![with(BooleanOp::Difference, b)];
    let job = w.scene.preview_stack_job(a, &base, &stack);
    assert!(job.same_inputs(&w.scene.preview_stack_job(a, &base, &stack)));
    let other_op = vec![with(BooleanOp::Union, b)];
    assert!(!job.same_inputs(&w.scene.preview_stack_job(a, &base, &other_op)));
    let moved = w.scene.preview_stack_job(a, &base, &stack);
    w.mv(b, 3.0);
    assert!(
        !job.same_inputs(&w.scene.preview_stack_job(a, &base, &stack)),
        "the tool moved"
    );
    assert!(job.same_inputs(&moved));
    let c = w.cube(5.0);
    assert!(!job.same_inputs(&w.scene.preview_stack_job(c, &base, &stack)));
}

#[test]
fn a_preview_result_is_installed_as_the_recorded_one_when_nothing_changed() {
    let (mut w, target, tool) = carved();
    let base = w
        .scene
        .node(target)
        .unwrap()
        .base_shared_mesh()
        .unwrap()
        .clone();
    let stack = vec![with(BooleanOp::Difference, tool)];
    let preview = w.scene.preview_stack_job(target, &base, &stack);
    let evaluated = preview.evaluated(preview.run(None).unwrap());
    let computed = evaluated.mesh.id();
    // The recorded stack reads what the preview read: its result is taken as is, no worker.
    let job = w.scene.next_stack_job().expect("out of date");
    assert!(preview.same_inputs(&job));
    assert!(w.scene.apply_stack_evaluated(&job, evaluated));
    assert_eq!(w.mesh_id(target), computed);
    assert!((w.volume(target) - 4.0).abs() < 1e-9);
    assert!(w.scene.next_stack_job().is_none(), "up to date");
}

#[test]
fn a_preview_result_is_refused_once_the_scene_moved_on() {
    let (mut w, target, tool) = carved();
    let base = w
        .scene
        .node(target)
        .unwrap()
        .base_shared_mesh()
        .unwrap()
        .clone();
    let stack = vec![with(BooleanOp::Difference, tool)];
    let preview = w.scene.preview_stack_job(target, &base, &stack);
    let evaluated = preview.evaluated(preview.run(None).unwrap());
    w.mv(tool, 3.0);
    assert!(!w.scene.apply_stack_evaluated(&preview, evaluated));
    // Still shown as before, and still out of date.
    assert!((w.volume(target) - 8.0).abs() < 1e-9);
    assert!(w.scene.next_stack_job().is_some());
}
