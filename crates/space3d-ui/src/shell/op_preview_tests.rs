//! The live preview of a mesh operator: shown, never recorded, dropped on apply / cancel / failure.

use glam::DVec3;
use space3d_core::{BevelShape, MeshOp, PrimitiveKind, RegionMode, edge_key};

use super::*;

fn setup() -> (Shell, NodeId) {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    // A new shell starts with a selected cube and a clean project.
    let shell = Shell::new(Layouts::default(), gpu);
    let id = shell.selection().unwrap();
    (shell, id)
}

fn top_face() -> u32 {
    let cube = PrimitiveKind::Cube.mesh();
    cube.faces()
        .find(|&f| cube.face_normal(f).dot(DVec3::Y) > 0.99)
        .unwrap()
        .index() as u32
}

fn extrude(id: NodeId, amount: f64, op: MeshOp) -> EditRequest {
    EditRequest::MeshOp {
        node: id,
        faces: vec![top_face()],
        op,
        amount,
        mode: RegionMode::Region,
        shape: BevelShape::default(),
    }
}

fn preview(request: EditRequest) -> EditRequest {
    EditRequest::PreviewOp(Box::new(request))
}

fn faces_drawn(shell: &Shell) -> usize {
    shell.scene_objects()[0].mesh.face_count()
}

#[test]
fn a_previewed_operator_is_shown_but_not_recorded() {
    let (mut shell, id) = setup();
    shell.apply(EditRequest::SelectFace(id, top_face()));
    shell.apply(preview(extrude(id, 0.5, MeshOp::Extrude)));
    assert_eq!(faces_drawn(&shell), 10, "the extruded cube is drawn");
    assert_eq!(
        shell
            .scene()
            .node(id)
            .unwrap()
            .base_mesh()
            .unwrap()
            .face_count(),
        6
    );
    assert!(!shell.has_unsaved_changes());
    assert!(shell.edit_error.is_none());

    // A new value replaces the previous preview.
    shell.apply(preview(extrude(id, 0.2, MeshOp::Inset)));
    assert_eq!(faces_drawn(&shell), 10, "an inset also adds four faces");

    shell.apply(EditRequest::CancelPreview);
    assert_eq!(faces_drawn(&shell), 6);
    shell.undo(); // nothing was recorded: the cube is still there
    assert_eq!(faces_drawn(&shell), 6);
}

#[test]
fn applying_the_operator_drops_the_preview_and_records_one_step() {
    let (mut shell, id) = setup();
    shell.apply(EditRequest::SelectFace(id, top_face()));
    shell.apply(preview(extrude(id, 0.5, MeshOp::Extrude)));
    shell.apply(extrude(id, 0.5, MeshOp::Extrude));
    assert!(shell.face_preview.is_none());
    assert_eq!(faces_drawn(&shell), 10);
    assert!(shell.has_unsaved_changes());
    shell.undo();
    assert_eq!(faces_drawn(&shell), 6, "one undo undoes the whole operator");
}

#[test]
fn a_preview_that_fails_leaves_no_preview_and_no_error() {
    let (mut shell, id) = setup();
    shell.apply(preview(extrude(id, 0.5, MeshOp::Extrude)));
    assert_eq!(faces_drawn(&shell), 10);
    shell.apply(preview(extrude(id, 50.0, MeshOp::Inset)));
    assert!(
        shell.face_preview.is_none(),
        "the old preview must not linger"
    );
    assert_eq!(faces_drawn(&shell), 6);
    assert!(shell.edit_error.is_none(), "dragging is not worth an error");
}

#[test]
fn edges_and_vertices_bevels_preview_too_and_other_requests_are_ignored() {
    let (mut shell, id) = setup();
    let cube = PrimitiveKind::Cube.mesh();
    let at = |p: DVec3| {
        cube.vertices()
            .find(|&v| (cube.position(v) - p).length() < 1e-9)
            .unwrap()
            .index() as u32
    };
    let a = at(DVec3::new(-1.0, 1.0, 1.0));
    let b = at(DVec3::new(1.0, 1.0, 1.0));
    shell.apply(preview(EditRequest::BevelEdges {
        node: id,
        edges: vec![edge_key(a, b)],
        amount: 0.2,
        shape: BevelShape::default(),
    }));
    assert!(faces_drawn(&shell) > 6, "the chamfer face is drawn");
    shell.apply(preview(EditRequest::BevelVertices {
        node: id,
        vertices: vec![a],
        amount: 0.2,
        shape: BevelShape::default(),
    }));
    assert_eq!(faces_drawn(&shell), 7, "the corner becomes a small face");
    shell.apply(preview(EditRequest::Select(None)));
    assert!(
        shell.face_preview.is_none(),
        "not an operator: nothing shown"
    );
    assert!(!shell.has_unsaved_changes());
}
