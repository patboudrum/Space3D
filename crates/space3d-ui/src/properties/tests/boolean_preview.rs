//! The boolean preview buttons of the Properties panel, driven by simulated clicks (ADR-0142).

use glam::DVec3;
use space3d_core::{BooleanOp, Transform};

use super::*;

/// A second cube, overlapping a corner of the harness's cube.
fn add_tool(h: &mut Harness) -> NodeId {
    let id = h.scene.allocate_id();
    let command = AddNode::new(id, "Thing", NodeKind::Mesh(PrimitiveKind::Cube))
        .with_transform(Transform::from_translation(DVec3::ONE));
    h.history.execute(&mut h.scene, command).unwrap();
    id
}

/// Picks `tool` in the "With" list.
fn pick(h: &mut Harness, tool: NodeId) {
    let at = h.centre("boolean-tool");
    h.click(at);
    let at = h.centre(&format!("boolean-tool-{}", tool.raw()));
    h.click(at);
}

fn key(h: &Harness, tool: NodeId, op: BooleanOp) -> crate::properties::boolean::PreviewKey {
    (h.node, tool, op, false)
}

#[test]
fn previewing_sends_the_choice_and_waits_for_an_object() {
    let mut h = Harness::cube(vec![]);
    let tool = add_tool(&mut h);

    let at = h.centre("boolean-preview");
    assert!(h.click(at).is_empty(), "nothing to preview yet");

    let at = h.centre("boolean-Union");
    h.click(at);
    pick(&mut h, tool);
    let at = h.centre("boolean-preview");
    assert_eq!(
        h.click(at),
        vec![EditRequest::PreviewBoolean {
            target: h.node,
            tool,
            op: BooleanOp::Union,
            keep_tool: false,
        }]
    );
    // The choice stays: the preview is not an edit and Apply is still there.
    assert!(!h.panel.marks.is_empty());
    let at = h.centre("boolean-apply");
    assert!(matches!(h.click(at)[..], [EditRequest::Boolean { .. }]));
}

#[test]
fn clicking_the_button_of_a_shown_preview_drops_it() {
    let mut h = Harness::cube(vec![]);
    let tool = add_tool(&mut h);
    pick(&mut h, tool);
    // The shell reports the preview of this very choice (Difference is the default).
    h.panel
        .set_boolean_preview(Some(key(&h, tool, BooleanOp::Difference)));
    let at = h.centre("boolean-preview");
    assert_eq!(h.click(at), vec![EditRequest::CancelBooleanPreview]);
}

#[test]
fn a_preview_of_another_choice_is_dropped_by_the_panel() {
    let mut h = Harness::cube(vec![]);
    let tool = add_tool(&mut h);
    pick(&mut h, tool);
    h.panel
        .set_boolean_preview(Some(key(&h, tool, BooleanOp::Difference)));
    assert!(h.frame(vec![]).is_empty(), "same choice: kept");

    // Another operation: the preview shown is not what Apply would do.
    let at = h.centre("boolean-Union");
    let requests = h.click(at);
    assert_eq!(requests, vec![EditRequest::CancelBooleanPreview]);
    // Said once: the shell has not answered yet, the panel does not insist.
    assert!(h.frame(vec![]).is_empty());
}

#[test]
fn a_preview_of_another_object_is_not_the_panels_business() {
    let mut h = Harness::cube(vec![]);
    let tool = add_tool(&mut h);
    pick(&mut h, tool);
    let other = (tool, h.node, BooleanOp::Union, false);
    h.panel.set_boolean_preview(Some(other));
    assert!(h.frame(vec![]).is_empty());
}

#[test]
fn the_preview_button_has_a_label_in_both_languages() {
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        let mut h = Harness::cube(vec![]);
        add_tool(&mut h);
        h.frame(vec![]);
        assert!(
            h.panel.marks.iter().any(|(n, _)| n == "boolean-preview"),
            "{language:?}"
        );
        let label = strings::properties(PropText::BooleanPreview);
        assert!(!label.is_empty() && !label.starts_with("props-"), "{label}");
        let hint = strings::properties(PropText::BooleanPreviewHint);
        assert!(!hint.is_empty() && !hint.starts_with("props-"), "{hint}");
    }
}
