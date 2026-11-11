//! The boolean section of the Properties panel, driven by simulated clicks.

use glam::DVec3;
use space3d_core::{BooleanOp, Transform};

use super::*;

/// A second cube, overlapping a corner of the harness's cube.
fn add_tool(h: &mut Harness, name: &str) -> NodeId {
    let id = h.scene.allocate_id();
    let command = AddNode::new(id, name, NodeKind::Mesh(PrimitiveKind::Cube))
        .with_transform(Transform::from_translation(DVec3::ONE));
    h.history.execute(&mut h.scene, command).unwrap();
    id
}

fn has(h: &Harness, name: &str) -> bool {
    h.panel.marks.iter().any(|(n, _)| n == name)
}

#[test]
fn nothing_to_combine_with_shows_a_hint_instead_of_the_controls() {
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        let mut h = Harness::cube(vec![]);
        assert!(h.frame(vec![]).is_empty());
        assert!(!has(&h, "boolean-apply"), "{language:?}");
        // A group, or a mesh that has children, is not a candidate either.
        let group = h.scene.allocate_id();
        h.history
            .execute(&mut h.scene, AddNode::new(group, "G", NodeKind::Group))
            .unwrap();
        let parent = add_tool(&mut h, "Parent");
        let child = h.scene.allocate_id();
        let command = AddNode::new(child, "Child", NodeKind::Group).under(Some(parent));
        h.history.execute(&mut h.scene, command).unwrap();
        assert!(h.frame(vec![]).is_empty());
        assert!(!has(&h, "boolean-apply"), "{language:?}");
    }
}

#[test]
fn picking_an_operation_and_an_object_then_apply_sends_one_request() {
    let mut h = Harness::cube(vec![]);
    let _other = add_tool(&mut h, "Other");
    let tool = add_tool(&mut h, "Thing");
    let before = h
        .scene
        .node(h.node)
        .unwrap()
        .mesh()
        .unwrap()
        .signed_volume();

    // Apply does nothing until an object is chosen.
    let at = h.centre("boolean-apply");
    assert!(h.click(at).is_empty());

    let at = h.centre("boolean-Union");
    assert!(h.click(at).is_empty(), "choosing is not an edit");
    let at = h.centre("boolean-tool");
    assert!(h.click(at).is_empty());
    let at = h.centre(&format!("boolean-tool-{}", tool.raw()));
    assert!(h.click(at).is_empty());

    let at = h.centre("boolean-apply");
    let requests = h.click(at);
    assert_eq!(
        requests,
        vec![EditRequest::Boolean {
            target: h.node,
            tool,
            op: BooleanOp::Union,
        }]
    );
    // The harness applied it like the shell: the tool is gone, the mesh grew by 8 - 1.
    assert!(!h.scene.contains(tool));
    let after = h
        .scene
        .node(h.node)
        .unwrap()
        .mesh()
        .unwrap()
        .signed_volume();
    assert!((after - before - 7.0).abs() < 1e-9);
    // The choice is forgotten: nothing is sent again and Apply waits for a new object.
    for _ in 0..3 {
        assert!(h.frame(vec![]).is_empty());
    }
    let at = h.centre("boolean-apply");
    assert!(h.click(at).is_empty());
}

#[test]
fn difference_is_the_default_operation() {
    let mut h = Harness::cube(vec![]);
    let tool = add_tool(&mut h, "Cutter");
    let at = h.centre("boolean-tool");
    h.click(at);
    let at = h.centre(&format!("boolean-tool-{}", tool.raw()));
    h.click(at);
    let at = h.centre("boolean-apply");
    let requests = h.click(at);
    assert!(matches!(
        requests[..],
        [EditRequest::Boolean {
            op: BooleanOp::Difference,
            ..
        }]
    ));
    let volume = h
        .scene
        .node(h.node)
        .unwrap()
        .mesh()
        .unwrap()
        .signed_volume();
    assert!((volume - 7.0).abs() < 1e-9);
}
