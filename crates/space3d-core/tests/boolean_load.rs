//! Loading a project and baking a stack without running a boolean on the calling thread
//! (ADR-0146): a deferred load leaves the booleans to the workers, and `ApplyModifiers` can take
//! the result a worker computed from a snapshot.

use glam::DVec3;
use serde_json::{Value, json};
use space3d_core::{
    AddNode, ApplyModifiers, BooleanOp, BooleanParams, History, Modifier, ModifierKind, NodeId,
    NodeKind, PrimitiveKind, Scene, SetModifiers, SetTransform, Transform, scene_from_json,
    scene_from_json_deferred, scene_to_json,
};

fn at(x: f64) -> Transform {
    Transform::from_translation(DVec3::new(x, 0.0, 0.0))
}

fn difference(tool: NodeId) -> Modifier {
    Modifier::new(ModifierKind::Boolean(BooleanParams {
        op: BooleanOp::Difference,
        tool: tool.raw(),
    }))
}

/// A cube at the origin minus a cube at x = 1, made by a scene that computes booleans itself.
fn carved() -> (Scene, NodeId, NodeId) {
    let mut scene = Scene::new();
    let mut history = History::default();
    let mut cube = |x: f64| {
        let id = scene.allocate_id();
        let command =
            AddNode::new(id, "Cube", NodeKind::Mesh(PrimitiveKind::Cube)).with_transform(at(x));
        history.execute(&mut scene, command).unwrap();
        id
    };
    let (target, tool) = (cube(0.0), cube(1.0));
    history
        .execute(
            &mut scene,
            SetModifiers::new(target, vec![difference(tool)]),
        )
        .unwrap();
    (scene, target, tool)
}

fn volume(scene: &Scene, id: NodeId) -> f64 {
    scene.node(id).unwrap().mesh().unwrap().signed_volume()
}

/// Plays the worker until no stack is out of date.
fn settle(scene: &mut Scene) {
    let mut rounds = 0;
    while let Some(job) = scene.next_stack_job() {
        let evaluation = job.run(None).unwrap();
        assert!(scene.apply_stack_result(&job, evaluation).is_some());
        rounds += 1;
        assert!(rounds < 20, "the jobs never end");
    }
}

#[test]
fn a_deferred_load_computes_no_boolean() {
    let (scene, target, tool) = carved();
    let text = scene_to_json(&scene).unwrap();
    let mut loaded = scene_from_json_deferred(&text).unwrap();
    assert!(loaded.deferred_booleans());
    // Shown without the boolean, with no "skipped" mark, and a job waits for a worker.
    assert!((volume(&loaded, target) - 8.0).abs() < 1e-9);
    let shown = loaded.node(target).unwrap().evaluated.as_ref().unwrap();
    assert!(shown.skipped.is_empty());
    assert_eq!(loaded.next_stack_job().map(|j| j.node()), Some(target));
    assert!(!loaded.stack_settled(target));
    assert!(loaded.node(tool).is_some());
    // Once the worker is done the scene is what the synchronous load gives.
    settle(&mut loaded);
    let sync = scene_from_json(&text).unwrap();
    assert!(!sync.deferred_booleans());
    assert_eq!(
        loaded.node(target).unwrap().mesh().unwrap(),
        sync.node(target).unwrap().mesh().unwrap()
    );
    assert!((volume(&loaded, target) - 4.0).abs() < 1e-9);
    assert!(loaded.stack_settled(target));
}

#[test]
fn the_other_modifiers_of_a_deferred_load_are_shown_at_once() {
    let (mut scene, target, tool) = carved();
    let mut history = History::default();
    // A stack that also mirrors: the mirror must not wait for the worker.
    let mirror = Modifier::new(ModifierKind::Mirror(Default::default()));
    history
        .execute(
            &mut scene,
            SetModifiers::new(target, vec![mirror, difference(tool)]),
        )
        .unwrap();
    let text = scene_to_json(&scene).unwrap();
    let loaded = scene_from_json_deferred(&text).unwrap();
    let node = loaded.node(target).unwrap();
    assert!(node.mesh().unwrap().faces().count() > 6, "mirror shown");
    assert!(loaded.next_stack_job().is_some());
}

#[test]
fn a_tool_missing_from_a_deferred_file_is_still_reported() {
    let (scene, target, tool) = carved();
    let mut doc: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    let nodes = doc["scene"]["nodes"].as_array_mut().unwrap();
    nodes.retain(|n| n["id"] != json!(tool.raw()));
    let mut loaded = scene_from_json_deferred(&doc.to_string()).unwrap();
    let skipped = |scene: &Scene| {
        scene
            .node(target)
            .unwrap()
            .evaluated
            .clone()
            .unwrap()
            .skipped
    };
    // Reported at once, and again by the worker (which is how the user hears about it).
    assert_eq!(skipped(&loaded), [0]);
    let job = loaded.next_stack_job().expect("the worker reports it");
    let evaluation = job.run(None).unwrap();
    let reported = loaded.apply_stack_result(&job, evaluation).unwrap();
    assert_eq!(reported.first().map(|(i, _)| *i), Some(0));
    assert_eq!(skipped(&loaded), [0]);
    assert!(loaded.next_stack_job().is_none());
}

#[test]
fn a_file_without_boolean_is_the_same_deferred_or_not() {
    let mut scene = Scene::new();
    let mut history = History::default();
    let id = scene.allocate_id();
    history
        .execute(
            &mut scene,
            AddNode::new(id, "Cube", NodeKind::Mesh(PrimitiveKind::Cube)),
        )
        .unwrap();
    let mirror = Modifier::new(ModifierKind::Mirror(Default::default()));
    history
        .execute(&mut scene, SetModifiers::new(id, vec![mirror]))
        .unwrap();
    let text = scene_to_json(&scene).unwrap();
    let (a, b) = (
        scene_from_json(&text).unwrap(),
        scene_from_json_deferred(&text).unwrap(),
    );
    assert_eq!(a.node(id).unwrap().mesh(), b.node(id).unwrap().mesh());
    assert!(b.next_stack_job().is_none());
}

/// A scene in deferred mode with the carved pair, computed.
fn deferred_carved() -> (Scene, History, NodeId, NodeId) {
    let (scene, target, tool) = carved();
    let mut scene = scene_from_json_deferred(&scene_to_json(&scene).unwrap()).unwrap();
    settle(&mut scene);
    (scene, History::default(), target, tool)
}

#[test]
fn a_stack_without_boolean_has_no_job_to_bake() {
    let (mut scene, mut history, target, tool) = deferred_carved();
    assert!(scene.apply_stack_job(target).is_some());
    // The tool has no modifier; neither has a stack with only disabled booleans.
    assert!(scene.apply_stack_job(tool).is_none());
    let mut off = difference(tool);
    off.enabled = false;
    history
        .execute(&mut scene, SetModifiers::new(target, vec![off]))
        .unwrap();
    assert!(scene.apply_stack_job(target).is_none());
}

#[test]
fn a_baked_result_equals_the_direct_bake_and_undoes() {
    let (mut scene, mut history, target, _) = deferred_carved();
    let before = scene.node(target).unwrap().mesh().unwrap().clone();
    let job = scene.apply_stack_job(target).unwrap();
    assert!(scene.stack_settled(target));
    let evaluation = job.run(None).unwrap();
    history
        .execute(&mut scene, ApplyModifiers::with_result(job, evaluation))
        .unwrap();
    let node = scene.node(target).unwrap();
    assert!(node.modifiers.is_empty());
    assert!((volume(&scene, target) - 4.0).abs() < 1e-9);
    // The same bake, done directly on a scene that computes its booleans itself.
    let (mut direct, target2, _) = carved();
    History::default()
        .execute(&mut direct, ApplyModifiers::new(target2))
        .unwrap();
    assert_eq!(
        scene.node(target).unwrap().mesh().unwrap(),
        direct.node(target2).unwrap().mesh().unwrap()
    );
    // One undo step puts the stack and its result back; redo bakes the same mesh again.
    history.undo(&mut scene).unwrap();
    assert_eq!(scene.node(target).unwrap().modifiers.len(), 1);
    assert_eq!(scene.node(target).unwrap().mesh().unwrap(), &before);
    history.redo(&mut scene).unwrap();
    assert!((volume(&scene, target) - 4.0).abs() < 1e-9);
}

#[test]
fn a_baked_result_is_refused_when_the_tool_moved_meanwhile() {
    let (mut scene, mut history, target, tool) = deferred_carved();
    let job = scene.apply_stack_job(target).unwrap();
    let evaluation = job.run(None).unwrap();
    history
        .execute(&mut scene, SetTransform::new(tool, at(3.0)))
        .unwrap();
    let result = history.execute(&mut scene, ApplyModifiers::with_result(job, evaluation));
    assert!(result.is_err());
    // Nothing changed: the stack is still there.
    assert_eq!(scene.node(target).unwrap().modifiers.len(), 1);
}

#[test]
fn a_baked_result_is_refused_when_the_stack_changed_meanwhile() {
    let (mut scene, mut history, target, _) = deferred_carved();
    let job = scene.apply_stack_job(target).unwrap();
    let evaluation = job.run(None).unwrap();
    history
        .execute(&mut scene, SetModifiers::new(target, Vec::new()))
        .unwrap();
    assert!(
        history
            .execute(&mut scene, ApplyModifiers::with_result(job, evaluation))
            .is_err()
    );
}

#[test]
fn a_stack_is_not_settled_while_its_tool_waits_for_a_worker() {
    let (mut scene, mut history, target, tool) = deferred_carved();
    // The tool becomes a boolean itself, out of date: the target reads it too early.
    let third = scene.allocate_id();
    history
        .execute(
            &mut scene,
            AddNode::new(third, "Cube", NodeKind::Mesh(PrimitiveKind::Cube)),
        )
        .unwrap();
    history
        .execute(&mut scene, SetModifiers::new(tool, vec![difference(third)]))
        .unwrap();
    assert!(!scene.stack_settled(tool));
    assert!(!scene.stack_settled(target), "its tool is out of date");
    settle(&mut scene);
    assert!(scene.stack_settled(target));
}

#[test]
fn a_stack_is_not_settled_while_a_tool_of_its_tool_moves() {
    let (mut scene, mut history, target, tool) = deferred_carved();
    let third = scene.allocate_id();
    history
        .execute(
            &mut scene,
            AddNode::new(third, "Cube", NodeKind::Mesh(PrimitiveKind::Cube))
                .with_transform(at(5.0)),
        )
        .unwrap();
    history
        .execute(&mut scene, SetModifiers::new(tool, vec![difference(third)]))
        .unwrap();
    settle(&mut scene);
    assert!(scene.stack_settled(target));
    // The tool keeps showing its old result while it waits: the target's own stamps still match,
    // yet what it would bake is out of date.
    history
        .execute(&mut scene, SetTransform::new(third, at(1.0)))
        .unwrap();
    assert!(!scene.stack_settled(tool));
    assert!(!scene.stack_settled(target));
    settle(&mut scene);
    assert!(scene.stack_settled(target));
}
