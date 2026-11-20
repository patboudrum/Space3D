//! Booleans computed off the UI thread: the result of a [`BooleanJob`] is applied only if the
//! scene still gives the same inputs (ADR-0140).

use glam::DVec3;
use space3d_core::{
    AddNode, ArrayParams, BooleanControl, BooleanJob, BooleanNodes, BooleanOp, BooleanRefusal,
    History, MeshError, Modifier, ModifierKind, NodeId, NodeKind, PrimitiveKind, RemoveNode, Scene,
    SceneError, SetModifiers, SetTransform, Transform,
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

    fn job(&self, a: NodeId, b: NodeId, op: BooleanOp) -> BooleanJob {
        BooleanJob::new(&self.scene, a, b, op).unwrap()
    }
}

/// Two primitive cubes (side 2, volume 8) overlapping on a slab 1.25 wide.
fn overlapping() -> (World, NodeId, NodeId) {
    let mut w = World::new();
    let (a, b) = (w.cube(0.0), w.cube(0.75));
    (w, a, b)
}

#[test]
fn a_precomputed_result_gives_the_same_scene_as_the_direct_command() {
    let (mut w, a, b) = overlapping();
    let direct = {
        let mut other = World::new();
        let (oa, ob) = (other.cube(0.0), other.cube(0.75));
        other
            .history
            .execute(
                &mut other.scene,
                BooleanNodes::new(oa, ob, BooleanOp::Union),
            )
            .unwrap();
        other.volume(oa)
    };

    let job = w.job(a, b, BooleanOp::Union);
    let mesh = job.run(None).unwrap();
    let command = BooleanNodes::with_result(a, b, job, mesh);
    w.history.execute(&mut w.scene, command).unwrap();

    assert!((w.volume(a) - direct).abs() < 1e-9);
    assert!((w.volume(a) - 11.0).abs() < 1e-9);
    assert!(w.scene.node(b).is_none(), "the tool is deleted");
    // One undo step puts everything back.
    assert_eq!(w.history.undo(&mut w.scene).unwrap(), Some("scene.boolean"));
    assert!(w.scene.node(b).is_some());
    assert!((w.volume(a) - 8.0).abs() < 1e-9);
}

#[test]
fn the_precomputed_mesh_is_used_as_is_not_computed_again() {
    let (mut w, a, b) = overlapping();
    // Computed for a union, then handed over under the same inputs: the scene must show it.
    let job = w.job(a, b, BooleanOp::Intersection);
    let mesh = job.run(None).unwrap();
    let id = mesh.id();
    w.history
        .execute(&mut w.scene, BooleanNodes::with_result(a, b, job, mesh))
        .unwrap();
    assert_eq!(w.scene.node(a).unwrap().shared_mesh().unwrap().id(), id);
    assert!((w.volume(a) - 5.0).abs() < 1e-9);
}

#[test]
fn moving_the_tool_meanwhile_refuses_the_result_and_changes_nothing() {
    let (mut w, a, b) = overlapping();
    let job = w.job(a, b, BooleanOp::Union);
    let mesh = job.run(None).unwrap();

    let from = w.scene.node(b).unwrap().transform;
    let to = Transform::from_translation(DVec3::new(5.0, 0.0, 0.0));
    w.history
        .execute(&mut w.scene, SetTransform::from_to(b, from, to))
        .unwrap();

    let before = w.scene.node(a).unwrap().shared_mesh().unwrap().id();
    let err = w
        .history
        .execute(&mut w.scene, BooleanNodes::with_result(a, b, job, mesh))
        .unwrap_err();
    assert_eq!(err, SceneError::Boolean(BooleanRefusal::Stale));
    assert!(w.scene.node(b).is_some(), "the tool is still there");
    assert_eq!(w.scene.node(a).unwrap().shared_mesh().unwrap().id(), before);
}

#[test]
fn changing_the_displayed_mesh_of_the_target_meanwhile_refuses_the_result() {
    let (mut w, a, b) = overlapping();
    let job = w.job(a, b, BooleanOp::Difference);
    let mesh = job.run(None).unwrap();

    let array = Modifier::new(ModifierKind::Array(ArrayParams {
        count: 2,
        relative: DVec3::new(0.0, 3.0, 0.0),
        constant: DVec3::ZERO,
        ..ArrayParams::default()
    }));
    w.history
        .execute(&mut w.scene, SetModifiers::new(a, vec![array]))
        .unwrap();

    let result = w
        .history
        .execute(&mut w.scene, BooleanNodes::with_result(a, b, job, mesh));
    assert_eq!(result, Err(SceneError::Boolean(BooleanRefusal::Stale)));
    assert!(w.scene.node(b).is_some());
}

#[test]
fn a_deleted_tool_refuses_the_result() {
    let (mut w, a, b) = overlapping();
    let job = w.job(a, b, BooleanOp::Union);
    let mesh = job.run(None).unwrap();
    w.history.execute(&mut w.scene, RemoveNode::new(b)).unwrap();
    let result = w
        .history
        .execute(&mut w.scene, BooleanNodes::with_result(a, b, job, mesh));
    assert_eq!(result, Err(SceneError::NotFound(b)));
}

#[test]
fn unrelated_edits_meanwhile_do_not_invalidate_the_result() {
    let (mut w, a, b) = overlapping();
    let job = w.job(a, b, BooleanOp::Union);
    let mesh = job.run(None).unwrap();
    let other = w.cube(10.0);
    w.history
        .execute(&mut w.scene, BooleanNodes::with_result(a, b, job, mesh))
        .unwrap();
    assert!(w.scene.node(other).is_some());
    assert!((w.volume(a) - 11.0).abs() < 1e-9);
}

#[test]
fn a_job_can_be_stopped_and_the_scene_is_left_alone() {
    let (w, a, b) = overlapping();
    let job = w.job(a, b, BooleanOp::Union);
    let control = BooleanControl::new();
    control.cancel();
    assert_eq!(job.run(Some(&control)).unwrap_err(), MeshError::Cancelled);
    assert!(w.scene.node(b).is_some());
    assert!((w.volume(a) - 8.0).abs() < 1e-9);
}

#[test]
fn a_job_refuses_what_the_command_refuses() {
    let (mut w, a, _) = overlapping();
    let group = w.scene.allocate_id();
    w.history
        .execute(&mut w.scene, AddNode::new(group, "Group", NodeKind::Group))
        .unwrap();
    assert!(BooleanJob::new(&w.scene, a, a, BooleanOp::Union).is_err());
    assert!(matches!(
        BooleanJob::new(&w.scene, a, group, BooleanOp::Union),
        Err(SceneError::NotAMesh(_))
    ));
}

#[test]
fn a_job_can_run_on_another_thread() {
    let (w, a, b) = overlapping();
    let job = w.job(a, b, BooleanOp::Union);
    let mesh = std::thread::spawn(move || job.run(None))
        .join()
        .unwrap()
        .unwrap();
    assert!((mesh.signed_volume() - 11.0).abs() < 1e-9);
}

#[test]
fn a_kept_tool_stays_untouched_with_its_children_and_undo_changes_only_the_target() {
    let (mut w, a, b) = overlapping();
    let child = w.scene.allocate_id();
    w.history
        .execute(
            &mut w.scene,
            AddNode::new(child, "Child", NodeKind::Group).under(Some(b)),
        )
        .unwrap();
    let tool_before = w.scene.node(b).unwrap().clone();
    let (nodes, steps) = (w.scene.walk().len(), w.history.undo_len());

    // Deleting the tool would take its child along: refused without the option.
    let refused = w
        .history
        .execute(&mut w.scene, BooleanNodes::new(a, b, BooleanOp::Union));
    assert_eq!(
        refused,
        Err(SceneError::Boolean(BooleanRefusal::ToolHasChildren))
    );

    let job = w.job(a, b, BooleanOp::Union);
    let mesh = job.run(None).unwrap();
    let command = BooleanNodes::with_result(a, b, job, mesh).keeping_tool(true);
    w.history.execute(&mut w.scene, command).unwrap();
    assert!((w.volume(a) - 11.0).abs() < 1e-9);
    assert_eq!(w.scene.walk().len(), nodes, "nothing was deleted");
    assert_eq!(*w.scene.node(b).unwrap(), tool_before);
    assert_eq!(w.history.undo_len(), steps + 1, "one undo step");

    assert_eq!(w.history.undo(&mut w.scene).unwrap(), Some("scene.boolean"));
    assert!((w.volume(a) - 8.0).abs() < 1e-9);
    assert_eq!(w.scene.walk().len(), nodes);
    assert_eq!(*w.scene.node(b).unwrap(), tool_before);
    w.history.redo(&mut w.scene).unwrap();
    assert!((w.volume(a) - 11.0).abs() < 1e-9);
    assert_eq!(*w.scene.node(b).unwrap(), tool_before);
}

#[test]
fn keeping_the_tool_still_refuses_what_a_boolean_refuses() {
    let (mut w, a, _) = overlapping();
    let far = w.cube(50.0);
    for (target, tool) in [(a, a), (a, far)] {
        let result = w.history.execute(
            &mut w.scene,
            BooleanNodes::new(target, tool, BooleanOp::Intersection).keeping_tool(true),
        );
        assert!(result.is_err(), "{target:?} / {tool:?}");
    }
    assert!((w.volume(a) - 8.0).abs() < 1e-9);
    assert!(w.scene.node(far).is_some());
}
