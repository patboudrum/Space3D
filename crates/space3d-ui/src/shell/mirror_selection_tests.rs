//! Modeling symmetry and the selection: images are lit, and a click on an image acts on its twin.

use glam::DVec3;
use space3d_core::{Axis, Element, NodeKind, PrimitiveKind};

use super::*;
use crate::viewport::SelectMode;

fn shell_with_cube(axis: Option<Axis>, mode: SelectMode) -> (Shell, NodeId) {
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
    shell.viewport.use_symmetry(mode, axis);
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

fn drawn(shell: &Shell, id: NodeId) -> (Vec<u32>, Vec<u32>) {
    let object = shell
        .scene_objects()
        .into_iter()
        .find(|o| o.node == id)
        .unwrap();
    (object.faces.to_vec(), object.mirror_faces.to_vec())
}

#[test]
fn the_mirror_image_of_a_selected_face_is_lit_but_not_selected() {
    let (mut shell, id) = shell_with_cube(Some(Axis::X), SelectMode::Face);
    let (right, left) = (
        face_at(&shell, id, DVec3::X),
        face_at(&shell, id, -DVec3::X),
    );
    shell.apply(EditRequest::SelectFace(id, right));
    // The selected face keeps the first tint, its image gets the second one.
    assert_eq!(drawn(&shell, id), (vec![right], vec![left]));
    assert_eq!(shell.faces, [right], "the selection itself stays one-sided");
}

#[test]
fn a_face_on_the_plane_is_its_own_image_and_shows_as_selected_only() {
    let (mut shell, id) = shell_with_cube(Some(Axis::X), SelectMode::Face);
    let top = face_at(&shell, id, DVec3::Y);
    shell.apply(EditRequest::SelectFace(id, top));
    assert_eq!(drawn(&shell, id), (vec![top], vec![]));
}

#[test]
fn both_sides_selected_leaves_no_second_tint() {
    let (mut shell, id) = shell_with_cube(None, SelectMode::Face);
    let (right, left) = (
        face_at(&shell, id, DVec3::X),
        face_at(&shell, id, -DVec3::X),
    );
    shell.apply(EditRequest::SelectFace(id, right));
    shell.apply(EditRequest::ToggleFace(id, left));
    shell.viewport.use_symmetry(SelectMode::Face, Some(Axis::X));
    assert_eq!(drawn(&shell, id).1, Vec::<u32>::new());
}

#[test]
fn nothing_extra_is_lit_without_symmetry_or_in_object_mode() {
    for (axis, mode) in [
        (None, SelectMode::Face),
        (Some(Axis::X), SelectMode::Object),
    ] {
        let (mut shell, id) = shell_with_cube(axis, mode);
        let right = face_at(&shell, id, DVec3::X);
        shell.apply(EditRequest::SelectFace(id, right));
        assert_eq!(drawn(&shell, id), (vec![right], vec![]));
    }
}

#[test]
fn a_ctrl_click_on_the_image_of_a_selected_face_takes_that_face_off() {
    let (mut shell, id) = shell_with_cube(Some(Axis::X), SelectMode::Face);
    let (right, left) = (
        face_at(&shell, id, DVec3::X),
        face_at(&shell, id, -DVec3::X),
    );
    let top = face_at(&shell, id, DVec3::Y);
    shell.apply(EditRequest::SelectFace(id, right));
    shell.apply(EditRequest::ToggleFace(id, left));
    assert!(
        shell.faces.is_empty(),
        "the lit image was clicked: {:?}",
        shell.faces
    );
    // Another face is added as usual, and it is its own image.
    shell.apply(EditRequest::SelectFace(id, right));
    shell.apply(EditRequest::ToggleFace(id, top));
    assert_eq!(shell.faces, [right, top]);
}

#[test]
fn a_plain_click_on_the_image_selects_it_alone() {
    let (mut shell, id) = shell_with_cube(Some(Axis::X), SelectMode::Face);
    let (right, left) = (
        face_at(&shell, id, DVec3::X),
        face_at(&shell, id, -DVec3::X),
    );
    shell.apply(EditRequest::SelectFace(id, right));
    shell.apply(EditRequest::SelectFace(id, left));
    assert_eq!(shell.faces, [left]);
}

#[test]
fn without_symmetry_the_other_side_is_added_like_any_face() {
    let (mut shell, id) = shell_with_cube(None, SelectMode::Face);
    let (right, left) = (
        face_at(&shell, id, DVec3::X),
        face_at(&shell, id, -DVec3::X),
    );
    shell.apply(EditRequest::SelectFace(id, right));
    shell.apply(EditRequest::ToggleFace(id, left));
    assert_eq!(shell.faces, [right, left]);
}

#[test]
fn a_ctrl_click_on_the_image_of_a_selected_vertex_or_edge_takes_it_off() {
    let (mut shell, id) = shell_with_cube(Some(Axis::X), SelectMode::Vertex);
    let corner = vertex_at(DVec3::new(1.0, 1.0, 1.0));
    let image = vertex_at(DVec3::new(-1.0, 1.0, 1.0));
    let other = vertex_at(DVec3::new(1.0, -1.0, 1.0));
    shell.apply(EditRequest::SelectElement(id, Element::Vertex(corner)));
    shell.apply(EditRequest::ToggleElement(id, Element::Vertex(image)));
    assert!(shell.elements.is_empty());
    shell.apply(EditRequest::SelectElement(id, Element::Vertex(corner)));
    shell.apply(EditRequest::ToggleElement(id, Element::Vertex(other)));
    assert_eq!(shell.elements.vertices, [corner, other]);

    let edge =
        |a: DVec3, b: DVec3| Element::Edge(space3d_core::edge_key(vertex_at(a), vertex_at(b)));
    let right = edge(DVec3::new(1.0, 1.0, 1.0), DVec3::new(1.0, 1.0, -1.0));
    let left = edge(DVec3::new(-1.0, 1.0, 1.0), DVec3::new(-1.0, 1.0, -1.0));
    shell.apply(EditRequest::SelectElement(id, right));
    shell.apply(EditRequest::ToggleElement(id, left));
    assert!(shell.elements.is_empty());
}

#[test]
fn a_pair_selected_before_the_symmetry_is_taken_off_one_side_at_a_time() {
    let (mut shell, id) = shell_with_cube(None, SelectMode::Face);
    let (right, left) = (
        face_at(&shell, id, DVec3::X),
        face_at(&shell, id, -DVec3::X),
    );
    shell.apply(EditRequest::SelectFace(id, right));
    shell.apply(EditRequest::ToggleFace(id, left));
    shell.viewport.use_symmetry(SelectMode::Face, Some(Axis::X));
    shell.apply(EditRequest::ToggleFace(id, left));
    assert_eq!(shell.faces, [right], "the face clicked, not its twin");
}

#[test]
fn an_element_of_another_object_is_never_taken_for_an_image() {
    let (mut shell, first) = shell_with_cube(Some(Axis::X), SelectMode::Vertex);
    shell.apply(EditRequest::Add {
        kind: NodeKind::Mesh(PrimitiveKind::Cube),
        parent: None,
    });
    let second = shell.selection().unwrap();
    assert_ne!(first, second);
    shell
        .viewport
        .use_symmetry(SelectMode::Vertex, Some(Axis::X));
    let corner = vertex_at(DVec3::new(1.0, 1.0, 1.0));
    let image = vertex_at(DVec3::new(-1.0, 1.0, 1.0));
    shell.apply(EditRequest::SelectElement(first, Element::Vertex(corner)));
    // Same index as the image of the selected vertex, but on the other cube.
    shell.apply(EditRequest::ToggleElement(second, Element::Vertex(image)));
    assert_eq!(shell.elements.node, Some(second));
    assert_eq!(shell.elements.vertices, [image]);
}
