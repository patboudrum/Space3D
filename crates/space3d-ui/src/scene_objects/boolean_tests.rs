//! A boolean modifier shown while its stack is being edited (ADR-0143): the live preview reads
//! the other object from the scene like the recorded evaluation does.

use glam::DVec3;
use space3d_core::{
    AddNode, BooleanOp, BooleanParams, History, Modifier, ModifierKind, NodeKind, PrimitiveKind,
    SetModifiers, SetTransform,
};

use super::*;

fn cube(scene: &mut Scene, history: &mut History, x: f64) -> NodeId {
    let id = scene.allocate_id();
    let at = Transform::from_translation(DVec3::new(x, 0.0, 0.0));
    let add = AddNode::new(id, "n", NodeKind::Mesh(PrimitiveKind::Cube)).with_transform(at);
    history.execute(scene, add).unwrap();
    id
}

fn boolean(op: BooleanOp, tool: NodeId) -> Modifier {
    Modifier::new(ModifierKind::Boolean(BooleanParams {
        op,
        tool: tool.raw(),
    }))
}

fn volume(objects: &[SceneObject], node: NodeId) -> f64 {
    objects
        .iter()
        .find(|o| o.node == node)
        .unwrap()
        .mesh
        .signed_volume()
}

#[test]
fn a_stack_being_edited_shows_its_boolean() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let target = cube(&mut scene, &mut history, 0.0);
    let tool = cube(&mut scene, &mut history, 1.0);
    let live = Some((target, vec![boolean(BooleanOp::Difference, tool)]));
    let shown = collect(&scene, None, (&[], &[]), None, (&None, &live));
    assert!((volume(&shown, target) - 4.0).abs() < 1e-9);
    assert!((volume(&shown, tool) - 8.0).abs() < 1e-9);
    // Nothing is recorded: without the live stack the target is whole.
    let plain = collect(&scene, None, (&[], &[]), None, (&None, &None));
    assert!((volume(&plain, target) - 8.0).abs() < 1e-9);
}

#[test]
fn a_recorded_boolean_is_drawn_from_the_scene_cache() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let target = cube(&mut scene, &mut history, 0.0);
    let tool = cube(&mut scene, &mut history, 1.0);
    let stack = vec![boolean(BooleanOp::Difference, tool)];
    history
        .execute(&mut scene, SetModifiers::new(target, stack))
        .unwrap();
    let first = collect(&scene, None, (&[], &[]), None, (&None, &None));
    assert!((volume(&first, target) - 4.0).abs() < 1e-9);
    let again = collect(&scene, None, (&[], &[]), None, (&None, &None));
    assert_eq!(
        first.iter().find(|o| o.node == target).unwrap().mesh.id(),
        again.iter().find(|o| o.node == target).unwrap().mesh.id(),
        "same mesh, no new GPU upload"
    );
    history
        .execute(
            &mut scene,
            SetTransform::new(tool, Transform::from_translation(DVec3::new(1.5, 0.0, 0.0))),
        )
        .unwrap();
    let moved = collect(&scene, None, (&[], &[]), None, (&None, &None));
    assert!((volume(&moved, target) - 6.0).abs() < 1e-9);
}
