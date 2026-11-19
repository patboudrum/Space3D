//! Modeling symmetry through the shell: previews and commits act on the mirror image too.

use glam::{DMat4, DVec3};
use space3d_core::{
    Axis, BevelShape, Element, MeshOp, NodeKind, PrimitiveKind, RegionMode, edge_key,
};

use super::*;
use crate::viewport::SelectMode;

fn shell_with_cube(axis: Option<Axis>) -> (Shell, NodeId) {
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
    shell.viewport.use_symmetry(SelectMode::Face, axis);
    (shell, id)
}

fn face_at(shell: &Shell, id: NodeId, centre: DVec3) -> u32 {
    let node = shell.scene().node(id).unwrap();
    (0..node.base_mesh().unwrap().face_count() as u32)
        .find(|&f| node.face_centroid(f).unwrap().distance(centre) < 1e-9)
        .unwrap()
}

fn vertex_at(p: DVec3) -> u32 {
    let cube = PrimitiveKind::Cube.mesh();
    cube.vertices()
        .find(|&v| cube.position(v).distance(p) < 1e-9)
        .unwrap()
        .index() as u32
}

/// `(min x, max x)` of the node's mesh.
fn x_range(shell: &Shell, id: NodeId) -> (f64, f64) {
    let mesh = shell.scene().node(id).unwrap().base_mesh().unwrap();
    mesh.positions()
        .iter()
        .fold((f64::MAX, f64::MIN), |(lo, hi), p| {
            (lo.min(p.x), hi.max(p.x))
        })
}

fn push_right(shell: &Shell, id: NodeId) -> (u32, DMat4) {
    (
        face_at(shell, id, DVec3::X),
        DMat4::from_translation(DVec3::new(0.5, 0.0, 0.0)),
    )
}

#[test]
fn a_face_drag_previews_and_commits_both_sides_and_undo_restores() {
    let (mut shell, id) = shell_with_cube(Some(Axis::X));
    let (face, delta) = push_right(&shell, id);
    shell.apply(EditRequest::PreviewFace {
        node: id,
        faces: vec![face],
        delta,
    });
    let (_, shown) = shell.face_preview.as_ref().expect("a preview");
    let xs: Vec<f64> = shown.mesh().positions().iter().map(|p| p.x).collect();
    assert!(xs.iter().any(|&x| (x - 1.5).abs() < 1e-9));
    assert!(
        xs.iter().any(|&x| (x + 1.5).abs() < 1e-9),
        "the image moves too"
    );

    let steps = shell.history.undo_len();
    shell.apply(EditRequest::CommitFace {
        node: id,
        faces: vec![face],
        delta,
    });
    assert_eq!(
        shell.history.undo_len(),
        steps + 1,
        "one step for both sides"
    );
    let (lo, hi) = x_range(&shell, id);
    assert!((lo + 1.5).abs() < 1e-9 && (hi - 1.5).abs() < 1e-9);
    shell.history.undo(&mut shell.scene).unwrap();
    let (lo, hi) = x_range(&shell, id);
    assert!((lo + 1.0).abs() < 1e-9 && (hi - 1.0).abs() < 1e-9);
}

#[test]
fn without_symmetry_only_the_face_moves() {
    let (mut shell, id) = shell_with_cube(None);
    let (face, delta) = push_right(&shell, id);
    shell.apply(EditRequest::CommitFace {
        node: id,
        faces: vec![face],
        delta,
    });
    let (lo, hi) = x_range(&shell, id);
    assert!((lo + 1.0).abs() < 1e-9 && (hi - 1.5).abs() < 1e-9);
}

#[test]
fn object_mode_ignores_the_symmetry() {
    let (mut shell, id) = shell_with_cube(Some(Axis::X));
    shell
        .viewport
        .use_symmetry(SelectMode::Object, Some(Axis::X));
    let (face, delta) = push_right(&shell, id);
    shell.apply(EditRequest::CommitFace {
        node: id,
        faces: vec![face],
        delta,
    });
    let (lo, _) = x_range(&shell, id);
    assert!((lo + 1.0).abs() < 1e-9);
}

#[test]
fn an_extrusion_selects_both_new_faces() {
    let (mut shell, id) = shell_with_cube(Some(Axis::X));
    let face = face_at(&shell, id, DVec3::X);
    shell.apply(EditRequest::MeshOp {
        node: id,
        faces: vec![face],
        op: MeshOp::Extrude,
        amount: 0.5,
        mode: RegionMode::Individual,
        shape: BevelShape::default(),
    });
    assert!(shell.edit_error.is_none());
    let (lo, hi) = x_range(&shell, id);
    assert!((lo + 1.5).abs() < 1e-9 && (hi - 1.5).abs() < 1e-9);
    assert_eq!(shell.faces.len(), 2, "the moved face and its image");
}

#[test]
fn the_operator_preview_shows_both_sides() {
    let (mut shell, id) = shell_with_cube(Some(Axis::X));
    let face = face_at(&shell, id, DVec3::X);
    shell.apply(EditRequest::PreviewOp(Box::new(EditRequest::MeshOp {
        node: id,
        faces: vec![face],
        op: MeshOp::Inset,
        amount: 0.2,
        mode: RegionMode::Individual,
        shape: BevelShape::default(),
    })));
    let (_, shown) = shell.face_preview.as_ref().expect("a preview");
    // Two faces inset: 8 + 2 * 4 vertices.
    assert_eq!(shown.mesh().vertex_count(), 16);
}

#[test]
fn elements_move_and_bevel_with_their_images() {
    let (mut shell, id) = shell_with_cube(Some(Axis::X));
    shell
        .viewport
        .use_symmetry(SelectMode::Vertex, Some(Axis::X));
    let corner = vertex_at(DVec3::new(1.0, 1.0, 1.0));
    shell.apply(EditRequest::SelectElement(id, Element::Vertex(corner)));
    let delta = DMat4::from_translation(DVec3::new(0.5, 0.0, 0.0));
    shell.apply(EditRequest::CommitElements {
        node: id,
        elements: shell.elements.clone(),
        delta,
    });
    let (lo, hi) = x_range(&shell, id);
    assert!((lo + 1.5).abs() < 1e-9 && (hi - 1.5).abs() < 1e-9);

    // A bevel of one vertical edge also bevels the opposite one.
    let (mut shell, id) = shell_with_cube(Some(Axis::X));
    shell.viewport.use_symmetry(SelectMode::Edge, Some(Axis::X));
    let edge = edge_key(
        vertex_at(DVec3::new(1.0, 1.0, 1.0)),
        vertex_at(DVec3::new(1.0, 1.0, -1.0)),
    );
    let bevel = |shell: &mut Shell, axis| {
        shell.viewport.use_symmetry(SelectMode::Edge, axis);
        shell.apply(EditRequest::PreviewOp(Box::new(EditRequest::BevelEdges {
            node: id,
            edges: vec![edge],
            amount: 0.2,
            shape: BevelShape::default(),
        })));
        shell.face_preview.as_ref().unwrap().1.mesh().vertex_count()
    };
    let with = bevel(&mut shell, Some(Axis::X));
    let without = bevel(&mut shell, None);
    assert_eq!(with, without + 2, "the opposite edge is bevelled too");
}
