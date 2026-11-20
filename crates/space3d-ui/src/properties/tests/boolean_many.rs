//! Several objects ticked in the boolean section (ADR-0148), driven by simulated clicks.

use glam::DVec3;
use space3d_core::{BooleanOp, RemoveNode, Transform};

use super::*;

fn add_tool(h: &mut Harness, name: &str, at: DVec3) -> NodeId {
    let id = h.scene.allocate_id();
    let command = AddNode::new(id, name, NodeKind::Mesh(PrimitiveKind::Cube))
        .with_transform(Transform::from_translation(at));
    h.history.execute(&mut h.scene, command).unwrap();
    id
}

/// Two tools overlapping opposite corners of the harness's cube.
fn two_tools(h: &mut Harness) -> (NodeId, NodeId) {
    (
        add_tool(h, "Right", DVec3::ONE),
        add_tool(h, "Left", -DVec3::ONE),
    )
}

fn toggle(h: &mut Harness, tool: NodeId) {
    let at = h.centre(&format!("boolean-tool-{}", tool.raw()));
    h.click(at);
}

fn volume(h: &Harness) -> f64 {
    h.scene
        .node(h.node)
        .unwrap()
        .mesh()
        .unwrap()
        .signed_volume()
}

#[test]
fn several_ticked_objects_make_one_request_in_id_order() {
    let mut h = Harness::cube(vec![]);
    let (right, left) = two_tools(&mut h);
    // Ticked in the opposite order: the request does not depend on it.
    toggle(&mut h, left);
    toggle(&mut h, right);
    let at = h.centre("boolean-apply");
    assert_eq!(
        h.click(at),
        vec![EditRequest::Boolean {
            target: h.node,
            tools: vec![right, left],
            op: BooleanOp::Difference,
            keep_tool: false,
        }]
    );
    // The harness applied it like the shell: 8 - 1 - 1, both tools gone, one step.
    assert!((volume(&h) - 6.0).abs() < 1e-9);
    assert!(!h.scene.contains(right) && !h.scene.contains(left));
    // The ticks are cleared: nothing to apply any more.
    h.frame(vec![]);
    assert!(!has_marked_enabled_apply(&mut h));
}

/// `true` if the Apply button would send something now.
fn has_marked_enabled_apply(h: &mut Harness) -> bool {
    h.frame(vec![]);
    match h.panel.marks.iter().find(|(n, _)| n == "boolean-apply") {
        Some(_) => {
            let at = h.centre("boolean-apply");
            !h.click(at).is_empty()
        }
        None => false,
    }
}

#[test]
fn unticking_an_object_removes_it_from_the_request() {
    let mut h = Harness::cube(vec![]);
    let (right, left) = two_tools(&mut h);
    toggle(&mut h, right);
    toggle(&mut h, left);
    toggle(&mut h, right);
    let at = h.centre("boolean-apply");
    let requests = h.click(at);
    assert!(matches!(
        &requests[..],
        [EditRequest::Boolean { tools, .. }] if *tools == vec![left]
    ));
    assert!(h.scene.contains(right), "the unticked one is not consumed");
}

#[test]
fn unticking_the_last_object_disables_apply_and_preview() {
    let mut h = Harness::cube(vec![]);
    let (right, _) = two_tools(&mut h);
    toggle(&mut h, right);
    toggle(&mut h, right);
    for button in ["boolean-apply", "boolean-preview"] {
        let at = h.centre(button);
        assert!(h.click(at).is_empty(), "{button}");
    }
}

#[test]
fn an_object_that_disappears_is_dropped_from_the_choice() {
    let mut h = Harness::cube(vec![]);
    let (right, left) = two_tools(&mut h);
    toggle(&mut h, right);
    toggle(&mut h, left);
    h.history
        .execute(&mut h.scene, RemoveNode::new(right))
        .unwrap();
    h.frame(vec![]);
    let at = h.centre("boolean-apply");
    let requests = h.click(at);
    assert!(matches!(
        &requests[..],
        [EditRequest::Boolean { tools, .. }] if *tools == vec![left]
    ));
}

#[test]
fn the_preview_carries_every_ticked_object_and_a_different_set_drops_it() {
    let mut h = Harness::cube(vec![]);
    let (right, left) = two_tools(&mut h);
    toggle(&mut h, right);
    toggle(&mut h, left);
    let at = h.centre("boolean-preview");
    assert_eq!(
        h.click(at),
        vec![EditRequest::PreviewBoolean {
            target: h.node,
            tools: vec![right, left],
            op: BooleanOp::Difference,
            keep_tool: false,
        }]
    );
    // The shell shows that very preview: the panel leaves it alone...
    h.panel.set_boolean_preview(Some((
        h.node,
        vec![right, left],
        BooleanOp::Difference,
        false,
    )));
    assert!(h.frame(vec![]).is_empty());
    // ... until the set of objects changes.
    toggle(&mut h, left);
    assert_eq!(h.frame(vec![]), vec![]);
    h.panel.set_boolean_preview(Some((
        h.node,
        vec![right, left],
        BooleanOp::Difference,
        false,
    )));
    assert_eq!(h.frame(vec![]), vec![EditRequest::CancelBooleanPreview]);
}

#[test]
fn the_hint_asks_to_tick_objects_until_one_is_ticked() {
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        let mut h = Harness::cube(vec![]);
        let (right, _) = two_tools(&mut h);
        h.frame(vec![]);
        let hint = strings::properties(PropText::BooleanChoose);
        assert!(
            !hint.is_empty() && hint != "props-boolean-choose",
            "{language:?}"
        );
        toggle(&mut h, right);
    }
}

#[test]
fn applying_clears_the_ticks_even_when_the_objects_are_kept() {
    let mut h = Harness::cube(vec![]);
    let (right, left) = two_tools(&mut h);
    let at = h.centre("boolean-keep");
    h.click(at);
    toggle(&mut h, right);
    toggle(&mut h, left);
    let at = h.centre("boolean-apply");
    assert_eq!(h.click(at).len(), 1);
    assert!(h.scene.contains(right) && h.scene.contains(left));
    // Nothing is ticked any more: applying again does nothing.
    let at = h.centre("boolean-apply");
    assert!(h.click(at).is_empty());
}
