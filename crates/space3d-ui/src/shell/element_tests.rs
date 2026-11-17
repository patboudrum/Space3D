//! Selecting edges and vertices through the shell, moving them and bevelling edges.

use glam::{DMat4, DVec3};
use space3d_core::{Element, ElementSelection, NodeKind, PrimitiveKind, edge_key};

use super::*;

fn shell_with_cube() -> (Shell, NodeId) {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    let mut shell = Shell::new(Layouts::default(), gpu);
    shell.apply(EditRequest::Add {
        kind: NodeKind::Mesh(PrimitiveKind::Cube),
        parent: None,
    });
    let id = shell.selection().unwrap();
    (shell, id)
}

fn vertex_at(p: DVec3) -> u32 {
    let cube = PrimitiveKind::Cube.mesh();
    cube.vertices()
        .find(|&v| (cube.position(v) - p).length() < 1e-9)
        .unwrap()
        .index() as u32
}

fn top_front() -> Element {
    Element::Edge(edge_key(
        vertex_at(DVec3::new(-1.0, 1.0, 1.0)),
        vertex_at(DVec3::new(1.0, 1.0, 1.0)),
    ))
}

fn bounds(shell: &Shell, id: NodeId) -> (DVec3, DVec3) {
    let objects = shell.scene_objects();
    objects
        .into_iter()
        .find(|o| o.node == id)
        .unwrap()
        .mesh
        .bounds()
        .unwrap()
}

#[test]
fn selecting_elements_replaces_toggles_and_is_dropped_by_other_selections() {
    let (mut shell, id) = shell_with_cube();
    shell.apply(EditRequest::SelectFace(id, 1));
    shell.apply(EditRequest::SelectElement(id, Element::Vertex(2)));
    assert!(shell.faces.is_empty(), "faces and elements do not mix");
    assert_eq!(shell.elements.vertices, [2]);
    shell.apply(EditRequest::ToggleElement(id, Element::Vertex(5)));
    assert_eq!(shell.elements.vertices, [2, 5]);
    shell.apply(EditRequest::ToggleElement(id, Element::Vertex(2)));
    assert_eq!(shell.elements.vertices, [5]);
    shell.apply(EditRequest::SelectElement(id, Element::Vertex(7)));
    assert_eq!(shell.elements.vertices, [7], "a plain click replaces");

    shell.apply(EditRequest::SelectFace(id, 0));
    assert!(shell.elements.is_empty());
    shell.apply(EditRequest::SelectElement(id, top_front()));
    shell.apply(EditRequest::Select(Some(id)));
    assert!(shell.elements.is_empty());
    shell.apply(EditRequest::ToggleElement(id, top_front()));
    shell.apply(EditRequest::ToggleFace(id, 3));
    assert!(shell.elements.is_empty() && shell.faces == [3]);
}

#[test]
fn elements_do_not_follow_the_selection_to_another_node() {
    let (mut shell, first) = shell_with_cube();
    shell.apply(EditRequest::SelectElement(first, Element::Vertex(1)));
    shell.apply(EditRequest::Add {
        kind: NodeKind::Mesh(PrimitiveKind::Cube),
        parent: None,
    });
    let second = shell.selection().unwrap();
    assert_ne!(first, second);
    assert!(shell.elements.of(Some(second)).is_none());
    assert!(shell.elements.is_empty(), "cleaned at the end of the edit");
    // Removing the node drops them too.
    shell.apply(EditRequest::SelectElement(second, Element::Vertex(1)));
    shell.apply(EditRequest::Remove(second));
    assert!(shell.elements.is_empty());
}

#[test]
fn a_vertex_drag_previews_then_commits_one_undo_step_and_keeps_the_selection() {
    let (mut shell, id) = shell_with_cube();
    let top_corner = vertex_at(DVec3::ONE);
    shell.apply(EditRequest::SelectElement(id, Element::Vertex(top_corner)));
    let elements = shell.elements.clone();
    let before = bounds(&shell, id);
    let up = DMat4::from_translation(DVec3::Y);

    shell.apply(EditRequest::PreviewElements {
        node: id,
        elements: elements.clone(),
        delta: up,
    });
    assert_eq!(bounds(&shell, id).1.y, 2.0, "the preview is drawn");
    assert!(
        shell.scene().node(id).unwrap().edited.is_none(),
        "a preview records nothing"
    );
    shell.apply(EditRequest::CommitElements {
        node: id,
        elements,
        delta: up,
    });
    assert_eq!(bounds(&shell, id).1.y, 2.0);
    assert_eq!(shell.elements.vertices, [top_corner], "still selected");
    assert!(shell.has_unsaved_changes());
    shell.undo();
    assert_eq!(bounds(&shell, id), before, "one undo restores the cube");
    assert_eq!(shell.elements.vertices, [top_corner]);
}

#[test]
fn a_drag_of_missing_elements_changes_nothing() {
    let (mut shell, id) = shell_with_cube();
    let mut elements = ElementSelection::default();
    elements.set(id, Element::Vertex(99));
    let before = bounds(&shell, id);
    shell.apply(EditRequest::PreviewElements {
        node: id,
        elements: elements.clone(),
        delta: DMat4::IDENTITY,
    });
    assert_eq!(bounds(&shell, id), before);
    shell.apply(EditRequest::CommitElements {
        node: id,
        elements,
        delta: DMat4::from_translation(DVec3::Y),
    });
    assert!(shell.edit_error.is_some());
    assert_eq!(bounds(&shell, id), before);
}

#[test]
fn bevelling_edges_is_one_undo_step_and_clears_the_elements() {
    let (mut shell, id) = shell_with_cube();
    let faces_before = shell
        .scene()
        .node(id)
        .unwrap()
        .base_mesh()
        .unwrap()
        .face_count();
    shell.apply(EditRequest::SelectElement(id, top_front()));
    let Element::Edge(edge) = top_front() else {
        unreachable!()
    };
    shell.apply(EditRequest::BevelEdges {
        node: id,
        edges: vec![edge],
        amount: 0.2,
        shape: space3d_core::BevelShape::default(),
    });
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    let faces_after = shell
        .scene()
        .node(id)
        .unwrap()
        .base_mesh()
        .unwrap()
        .face_count();
    assert!(faces_after > faces_before);
    assert!(shell.elements.is_empty());
    shell.undo();
    let restored = shell
        .scene()
        .node(id)
        .unwrap()
        .base_mesh()
        .unwrap()
        .face_count();
    assert_eq!(restored, faces_before);
}

#[test]
fn a_refused_bevel_leaves_no_trace_and_keeps_the_selection() {
    let (mut shell, id) = shell_with_cube();
    shell.apply(EditRequest::SelectElement(id, top_front()));
    let Element::Edge(edge) = top_front() else {
        unreachable!()
    };
    let unsaved = shell.has_unsaved_changes();
    shell.apply(EditRequest::BevelEdges {
        node: id,
        edges: vec![edge],
        amount: 0.0,
        shape: space3d_core::BevelShape::default(),
    });
    assert!(shell.edit_error.is_some(), "a zero width is refused");
    assert_eq!(shell.elements.edges, [edge]);
    assert_eq!(shell.has_unsaved_changes(), unsaved);
}

#[test]
fn undo_drops_the_elements_that_no_longer_exist() {
    let (mut shell, id) = shell_with_cube();
    let Element::Edge(edge) = top_front() else {
        unreachable!()
    };
    shell.apply(EditRequest::BevelEdges {
        node: id,
        edges: vec![edge],
        amount: 0.2,
        shape: space3d_core::BevelShape::default(),
    });
    let beveled = shell
        .scene()
        .node(id)
        .unwrap()
        .base_mesh()
        .unwrap()
        .vertex_count();
    assert!(beveled > 8);
    // A vertex that only the bevelled mesh has, and one that both have.
    shell.apply(EditRequest::SelectElement(
        id,
        Element::Vertex(beveled as u32 - 1),
    ));
    shell.apply(EditRequest::ToggleElement(id, Element::Vertex(1)));
    shell.undo();
    assert_eq!(shell.elements.vertices, [1]);
}

#[test]
fn a_multi_segment_bevel_is_still_one_undo_step() {
    let (mut shell, id) = shell_with_cube();
    let faces = |shell: &Shell| {
        shell
            .scene()
            .node(id)
            .unwrap()
            .base_mesh()
            .unwrap()
            .face_count()
    };
    let before = faces(&shell);
    let Element::Edge(edge) = top_front() else {
        unreachable!()
    };
    shell.apply(EditRequest::BevelEdges {
        node: id,
        edges: vec![edge],
        amount: 0.2,
        shape: space3d_core::BevelShape {
            segments: 5,
            profile: 1.0,
        },
    });
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    assert_eq!(faces(&shell), before + 5);
    shell.undo();
    assert_eq!(faces(&shell), before);
    // Too many segments are refused without touching the scene.
    shell.apply(EditRequest::BevelEdges {
        node: id,
        edges: vec![edge],
        amount: 0.2,
        shape: space3d_core::BevelShape {
            segments: 99,
            profile: 1.0,
        },
    });
    assert!(shell.edit_error.is_some());
    assert_eq!(faces(&shell), before);
}

#[test]
fn bevelling_vertices_is_one_undo_step_and_clears_the_elements() {
    let (mut shell, id) = shell_with_cube();
    let faces = |shell: &Shell| {
        shell
            .scene()
            .node(id)
            .unwrap()
            .base_mesh()
            .unwrap()
            .face_count()
    };
    let before = faces(&shell);
    shell.apply(EditRequest::SelectElement(id, Element::Vertex(0)));
    shell.apply(EditRequest::BevelVertices {
        node: id,
        vertices: vec![0],
        amount: 0.2,
        shape: space3d_core::BevelShape::default(),
    });
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    assert_eq!(faces(&shell), before + 1);
    assert!(shell.elements.is_empty());
    shell.undo();
    assert_eq!(faces(&shell), before);
    // A refused bevel (too wide for the edges) leaves no trace and keeps the selection.
    shell.apply(EditRequest::SelectElement(id, Element::Vertex(0)));
    let unsaved = shell.has_unsaved_changes();
    shell.apply(EditRequest::BevelVertices {
        node: id,
        vertices: vec![0],
        amount: 50.0,
        shape: space3d_core::BevelShape::default(),
    });
    assert!(shell.edit_error.is_some());
    assert_eq!(shell.elements.vertices, [0]);
    assert_eq!(faces(&shell), before);
    assert_eq!(shell.has_unsaved_changes(), unsaved);
}
