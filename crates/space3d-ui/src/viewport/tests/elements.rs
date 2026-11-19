//! Edge and vertex modes: picking, switching modes, the bevel button and the gizmo.

use super::*;
use crate::viewport::gizmo;
use space3d_core::{Element, ElementSelection, edge_key};

/// A cube (edge 2, 40 px per unit at its front face) with the viewport in the mode of `number`.
fn in_mode(number: Key) -> Harness {
    let mut h = Harness::new();
    h.selection = Some(h.cube);
    h.hover();
    h.frame(vec![key(number)], Modifiers::NONE);
    h
}

fn context(h: &Harness) -> ViewportContext<'_> {
    ViewportContext {
        scene: &h.scene,
        selection: h.selection,
        faces: &h.faces,
        elements: &h.elements,
        mesh_preview: &None,
        modifier_preview: &None,
        preview: None,
        view: Some(test_view()),
    }
}

/// Index of the cube vertex at `p`.
fn vertex_at(p: DVec3) -> u32 {
    let cube = PrimitiveKind::Cube.mesh();
    cube.vertices()
        .find(|&v| (cube.position(v) - p).length() < 1e-9)
        .unwrap()
        .index() as u32
}

fn click_with(h: &mut Harness, at: egui::Pos2, mods: Modifiers) -> Vec<EditRequest> {
    let mut all = Vec::new();
    for events in [
        vec![Event::PointerMoved(at)],
        vec![button(at, PointerButton::Primary, true, mods)],
        vec![button(at, PointerButton::Primary, false, mods)],
    ] {
        all.extend(h.frame(events, mods).1);
    }
    all
}

fn select_edges(h: &mut Harness, edges: &[(DVec3, DVec3)]) {
    h.elements = ElementSelection::default();
    for &(a, b) in edges {
        h.elements
            .toggle(h.cube, Element::Edge(edge_key(vertex_at(a), vertex_at(b))));
    }
}

/// Edge mode with the bottom edge of the front face selected.
pub(super) fn select_front_bottom_edge() -> Harness {
    let mut h = in_mode(Key::Num3);
    select_edges(
        &mut h,
        &[(DVec3::new(-1.0, -1.0, 1.0), DVec3::new(1.0, -1.0, 1.0))],
    );
    h.frame(vec![], Modifiers::NONE);
    h
}

#[test]
fn edge_mode_picks_the_edge_of_the_hit_face_nearest_to_the_click() {
    let mut h = in_mode(Key::Num3);
    assert_eq!(h.panel.select_mode(), SelectMode::Edge);
    let cube = h.cube;
    // The front face spans 160..240 x 110..190: the click is 2 px under its top edge.
    let top = Element::Edge(edge_key(
        vertex_at(DVec3::new(-1.0, 1.0, 1.0)),
        vertex_at(DVec3::new(1.0, 1.0, 1.0)),
    ));
    let at = pos2(215.0, 112.0);
    assert_eq!(
        click_with(&mut h, at, Modifiers::NONE),
        vec![EditRequest::SelectElement(cube, top)]
    );
    assert_eq!(
        click_with(&mut h, at, Modifiers::SHIFT),
        vec![EditRequest::ToggleElement(cube, top)]
    );
    // The middle of the face is far from every edge: a plain click clears the elements (and
    // keeps the object), Shift+click leaves the selection alone.
    let middle = pos2(180.0, 130.0);
    assert_eq!(
        click_with(&mut h, middle, Modifiers::NONE),
        vec![EditRequest::Select(Some(cube))]
    );
    assert!(click_with(&mut h, middle, Modifiers::SHIFT).is_empty());
    assert_eq!(
        click_with(&mut h, pos2(20.0, 200.0), Modifiers::NONE),
        vec![EditRequest::Select(None)]
    );
}

#[test]
fn vertex_mode_picks_the_nearest_corner() {
    let mut h = in_mode(Key::Num4);
    assert_eq!(h.panel.select_mode(), SelectMode::Vertex);
    let corner = Element::Vertex(vertex_at(DVec3::new(1.0, 1.0, 1.0)));
    let cube = h.cube;
    assert_eq!(
        click_with(&mut h, pos2(237.0, 113.0), Modifiers::NONE),
        vec![EditRequest::SelectElement(cube, corner)]
    );
    assert_eq!(
        click_with(&mut h, pos2(237.0, 113.0), Modifiers::SHIFT),
        vec![EditRequest::ToggleElement(cube, corner)]
    );
    // Nearer to the corner than to the others, but beyond the pick radius.
    assert_eq!(
        click_with(&mut h, pos2(225.0, 125.0), Modifiers::NONE),
        vec![EditRequest::Select(Some(cube))]
    );
}

#[test]
fn changing_the_kind_of_element_drops_the_selection() {
    let mut h = in_mode(Key::Num3);
    select_edges(
        &mut h,
        &[(DVec3::new(-1.0, 1.0, 1.0), DVec3::new(1.0, 1.0, 1.0))],
    );
    let cube = h.cube;
    let (_, requests) = h.frame(vec![key(Key::Num4)], Modifiers::NONE);
    assert_eq!(requests, vec![EditRequest::Select(Some(cube))]);
    // The shell has dropped them: an empty selection has nothing more to drop, and pressing the
    // key of the current mode keeps everything.
    h.elements.clear();
    assert!(h.frame(vec![key(Key::Num3)], Modifiers::NONE).1.is_empty());
    h.elements.set(
        h.cube,
        Element::Edge(edge_key(vertex_at(DVec3::ONE), vertex_at(DVec3::NEG_ONE))),
    );
    assert!(h.frame(vec![key(Key::Num3)], Modifiers::NONE).1.is_empty());
    h.elements.clear();
    assert!(h.frame(vec![key(Key::Num2)], Modifiers::NONE).1.is_empty());
    assert_eq!(h.panel.select_mode(), SelectMode::Face);
}

#[test]
fn the_bevel_button_shows_with_edges_and_sends_them() {
    let mut h = in_mode(Key::Num3);
    h.frame(vec![], Modifiers::NONE);
    assert!(h.panel.tool_rects.is_empty(), "no edge: no tool");
    let edge = (DVec3::new(-1.0, 1.0, 1.0), DVec3::new(1.0, 1.0, 1.0));
    select_edges(&mut h, &[edge]);
    h.frame(vec![], Modifiers::NONE);
    let [(op, rect)] = h.panel.tool_rects.as_slice() else {
        panic!("one button expected: {:?}", h.panel.tool_rects);
    };
    assert_eq!(*op, MeshOp::Bevel);
    let rect = *rect;
    assert_eq!(
        h.click(rect.center()),
        vec![EditRequest::BevelEdges {
            node: h.cube,
            edges: h.elements.edges.clone(),
            amount: 0.1,
            shape: space3d_core::BevelShape::default(),
        }]
    );
}

#[test]
fn the_bevel_button_in_vertex_mode_sends_the_vertices() {
    let mut h = in_mode(Key::Num4);
    h.frame(vec![], Modifiers::NONE);
    assert!(h.panel.tool_rects.is_empty(), "no vertex: no tool");
    // Edges selected in another mode do not count.
    h.elements.set(h.cube, Element::Vertex(0));
    h.elements.toggle(h.cube, Element::Vertex(3));
    h.frame(vec![], Modifiers::NONE);
    let [(op, rect)] = h.panel.tool_rects.as_slice() else {
        panic!("one button expected: {:?}", h.panel.tool_rects);
    };
    assert_eq!(*op, MeshOp::Bevel);
    let rect = *rect;
    assert_eq!(
        h.click(rect.center()),
        vec![EditRequest::BevelVertices {
            node: h.cube,
            vertices: vec![0, 3],
            amount: 0.1,
            shape: space3d_core::BevelShape::default(),
        }]
    );
}

#[test]
fn the_gizmo_moves_the_selected_vertices_and_sits_at_their_centre() {
    let mut h = in_mode(Key::Num4);
    for p in [DVec3::new(-1.0, 1.0, 1.0), DVec3::new(1.0, 1.0, 1.0)] {
        h.elements.toggle(h.cube, Element::Vertex(vertex_at(p)));
    }
    let target = h.panel.gizmo_target(&context(&h)).expect("target");
    let pivot = DVec3::new(0.0, 1.0, 1.0);
    assert!(target.faces, "the gizmo drives elements, not the object");
    assert!((target.local.translation - pivot).length() < 1e-12);

    let (view, rect) = (test_view(), Harness::rect());
    let start = view.project(pivot, rect).unwrap();
    let on_handle = (6..200)
        .map(|dx| pos2(start.x + dx as f32, start.y))
        .find(|&p| gizmo::hit_test(&view, rect, GizmoMode::Move, &target, p) == Some(0))
        .expect("the X handle starts right of the pivot");
    let requests = h.drag(
        on_handle,
        &[
            on_handle + Vec2::new(10.0, 0.0),
            on_handle + Vec2::new(40.0, 0.0),
        ],
        Modifiers::NONE,
    );
    let carried = |r: &EditRequest| match r {
        EditRequest::PreviewElements { elements, .. }
        | EditRequest::CommitElements { elements, .. } => Some(*elements == h.elements),
        _ => None,
    };
    let seen: Vec<bool> = requests.iter().filter_map(carried).collect();
    assert!(seen.len() >= 3 && seen.iter().all(|&b| b), "{requests:?}");
    let Some(EditRequest::CommitElements { delta, .. }) = requests.last() else {
        panic!("the drag must end with one commit: {requests:?}");
    };
    let shift = delta.w_axis.truncate();
    assert!(shift.x > 0.5 && shift.y.abs() < 1e-6, "{shift:?}");
    assert!(
        !requests
            .iter()
            .any(|r| matches!(r, EditRequest::Preview(..) | EditRequest::Commit { .. })),
        "the object must not be touched: {requests:?}"
    );
}

#[test]
fn without_elements_the_gizmo_moves_the_object() {
    let h = in_mode(Key::Num3);
    let target = h.panel.gizmo_target(&context(&h)).expect("target");
    assert!(!target.faces);
}

/// What `elements::draw` paints for `ctx` in `mode`.
fn paint(ctx: &ViewportContext, mode: SelectMode) -> Vec<egui::Shape> {
    paint_with(ctx, mode, None)
}

/// [`paint`] with a modeling symmetry `axis`.
fn paint_with(ctx: &ViewportContext, mode: SelectMode, axis: Option<Axis>) -> Vec<egui::Shape> {
    let input = RawInput {
        screen_rect: Some(Harness::rect()),
        ..Default::default()
    };
    let mut output = egui::Context::default().run_ui(input, |ui| {
        crate::viewport::elements::draw(
            ui.painter(),
            &test_view(),
            Harness::rect(),
            ctx,
            (mode, axis),
        );
    });
    output.textures_delta.clear(); // no GPU in tests
    output.shapes.into_iter().map(|s| s.shape).collect()
}

/// What `elements::draw` paints for the harness's selection in `mode`.
fn painted(h: &Harness, mode: SelectMode) -> Vec<egui::Shape> {
    paint(&context(h), mode)
}

/// Screen position of a cube corner.
fn screen(p: DVec3) -> egui::Pos2 {
    test_view().project(p, Harness::rect()).unwrap()
}

fn segments(shapes: &[egui::Shape]) -> Vec<([egui::Pos2; 2], f32)> {
    shapes
        .iter()
        .filter_map(|s| match s {
            egui::Shape::LineSegment { points, stroke } => Some((*points, stroke.width)),
            _ => None,
        })
        .collect()
}

fn circles(shapes: &[egui::Shape]) -> Vec<(egui::Pos2, f32)> {
    shapes
        .iter()
        .filter_map(|s| match s {
            egui::Shape::Circle(c) => Some((c.center, c.radius)),
            _ => None,
        })
        .collect()
}

#[test]
fn edge_mode_draws_the_visible_edges_and_the_selected_ones_thicker() {
    let mut h = in_mode(Key::Num3);
    let edge = (DVec3::new(-1.0, 1.0, 1.0), DVec3::new(1.0, 1.0, 1.0));
    let drawn = segments(&painted(&h, SelectMode::Edge));
    assert_eq!(
        drawn.len(),
        4,
        "only the four edges of the face turned to the camera"
    );
    assert!(drawn.iter().all(|&(_, width)| width == 1.0));
    assert!(circles(&painted(&h, SelectMode::Edge)).is_empty());

    select_edges(&mut h, &[edge]);
    let drawn = segments(&painted(&h, SelectMode::Edge));
    let thick: Vec<_> = drawn.iter().filter(|&&(_, w)| w > 1.0).collect();
    let [(points, _)] = thick.as_slice() else {
        panic!("one selected edge: {drawn:?}");
    };
    let expected = [screen(edge.0), screen(edge.1)];
    for (got, want) in points.iter().zip(expected) {
        assert!((*got - want).length() < 1e-3, "{points:?} vs {expected:?}");
    }
    // Object and face modes draw nothing.
    assert!(painted(&h, SelectMode::Object).is_empty());
    assert!(painted(&h, SelectMode::Face).is_empty());
}

#[test]
fn an_edge_on_the_far_side_is_still_drawn_when_selected() {
    let mut h = in_mode(Key::Num3);
    let back = (DVec3::new(-1.0, 1.0, -1.0), DVec3::new(1.0, 1.0, -1.0));
    select_edges(&mut h, &[back]);
    let drawn = segments(&painted(&h, SelectMode::Edge));
    assert_eq!(drawn.iter().filter(|&&(_, w)| w > 1.0).count(), 1);
    assert_eq!(
        drawn.len(),
        5,
        "the four visible edges and the selected one"
    );
}

#[test]
fn vertex_mode_draws_dots_and_larger_ones_for_the_selection() {
    let mut h = in_mode(Key::Num4);
    let dots = circles(&painted(&h, SelectMode::Vertex));
    assert_eq!(
        dots.len(),
        4,
        "the four corners of the face turned to the camera"
    );
    let corner = DVec3::new(1.0, -1.0, 1.0);
    h.elements.set(h.cube, Element::Vertex(vertex_at(corner)));
    let dots = circles(&painted(&h, SelectMode::Vertex));
    let big: Vec<_> = dots.iter().filter(|&&(_, r)| r > 3.0).collect();
    let [(centre, _)] = big.as_slice() else {
        panic!("one selected vertex: {dots:?}");
    };
    assert!((*centre - screen(corner)).length() < 1e-3);
    assert!(segments(&painted(&h, SelectMode::Vertex)).is_empty());
}

#[test]
fn the_drawing_follows_the_drag_preview_mesh() {
    let mut h = in_mode(Key::Num4);
    let corner = DVec3::new(1.0, 1.0, 1.0);
    h.elements.set(h.cube, Element::Vertex(vertex_at(corner)));
    let mut moved_sel = ElementSelection::default();
    moved_sel.set(h.cube, Element::Vertex(vertex_at(corner)));
    let moved = space3d_core::transform_elements(
        &h.scene,
        h.cube,
        &moved_sel,
        glam::DMat4::from_translation(DVec3::new(0.0, 0.5, 0.0)),
    )
    .unwrap();
    let preview = Some((h.cube, moved));
    let ctx = ViewportContext {
        mesh_preview: &preview,
        ..context(&h)
    };
    let shapes = paint(&ctx, SelectMode::Vertex);
    let big: Vec<_> = circles(&shapes)
        .into_iter()
        .filter(|&(_, r)| r > 3.0)
        .collect();
    let [(centre, _)] = big.as_slice() else {
        panic!("{big:?}");
    };
    assert!((*centre - screen(corner + DVec3::new(0.0, 0.5, 0.0))).length() < 1e-3);
}

#[test]
fn the_bevel_shape_travels_with_the_edge_and_face_requests() {
    let shape = space3d_core::BevelShape {
        segments: 4,
        profile: 0.5,
    };
    // Edges.
    let mut h = in_mode(Key::Num3);
    let edge = (DVec3::new(-1.0, 1.0, 1.0), DVec3::new(1.0, 1.0, 1.0));
    select_edges(&mut h, &[edge]);
    h.panel.amounts.shape = shape;
    h.frame(vec![], Modifiers::NONE);
    let rect = h.panel.tool_rects[0].1;
    let requests = h.click(rect.center());
    assert!(
        matches!(&requests[..], [EditRequest::BevelEdges { shape: s, .. }] if *s == shape),
        "{requests:?}"
    );

    // Faces: the shape fields sit on a second row, out of the way of the buttons.
    let mut h = in_mode(Key::Num2);
    h.faces = vec![2];
    h.panel.amounts.shape = shape;
    h.frame(vec![], Modifiers::NONE);
    let rect = h.panel.tool_rects[0].1;
    let requests = h.click(rect.center());
    assert!(
        matches!(&requests[..], [EditRequest::MeshOp { op: MeshOp::Bevel, shape: s, .. }] if *s == shape),
        "{requests:?}"
    );
    assert_eq!(h.panel.tool_rects.len(), 3, "still one button per operator");
}

#[test]
fn symmetry_buttons_show_in_element_modes_pick_one_axis_and_toggle_off() {
    let mut h = Harness::new();
    h.selection = Some(h.cube);
    h.frame(vec![], Modifiers::NONE);
    assert!(
        h.panel.symmetry_rects.is_empty(),
        "object mode: no symmetry"
    );
    h.panel.use_symmetry(SelectMode::Vertex, Some(Axis::Y));
    assert_eq!(h.panel.model_symmetry(), Some(Axis::Y));
    h.hover();
    let rect_of = |h: &Harness, axis: Axis| {
        h.panel
            .symmetry_rects
            .iter()
            .find(|(a, _)| *a == axis)
            .map(|(_, r)| *r)
            .expect("a button per axis")
    };
    assert_eq!(h.panel.symmetry_rects.len(), 3);
    let x = rect_of(&h, Axis::X);
    assert!(h.click(x.center()).is_empty(), "UI state: nothing recorded");
    assert_eq!(
        h.panel.model_symmetry(),
        Some(Axis::X),
        "one axis at a time"
    );
    h.frame(vec![], Modifiers::NONE);
    let x = rect_of(&h, Axis::X);
    h.click(x.center());
    assert_eq!(
        h.panel.model_symmetry(),
        None,
        "a second click turns it off"
    );
}

#[test]
fn symmetry_does_not_apply_in_object_mode() {
    let mut h = Harness::new();
    h.panel.use_symmetry(SelectMode::Object, Some(Axis::X));
    assert_eq!(h.panel.model_symmetry(), None);
    h.panel.use_symmetry(SelectMode::Face, Some(Axis::X));
    assert_eq!(h.panel.model_symmetry(), Some(Axis::X));
}

#[test]
fn the_mirror_images_of_selected_elements_are_drawn_fainter() {
    let mut h = in_mode(Key::Num4);
    let (right, left) = (DVec3::new(1.0, 1.0, 1.0), DVec3::new(-1.0, 1.0, 1.0));
    h.elements.set(h.cube, Element::Vertex(vertex_at(right)));
    let big = |shapes: &[egui::Shape], at: DVec3, radius: f32| {
        circles(shapes)
            .iter()
            .any(|&(p, r)| (p - screen(at)).length() < 0.5 && r == radius)
    };
    let plain = paint_with(&context(&h), SelectMode::Vertex, None);
    assert!(big(&plain, right, 5.0));
    assert!(!big(&plain, left, 3.5), "no symmetry: no image");
    let mirrored = paint_with(&context(&h), SelectMode::Vertex, Some(Axis::X));
    assert!(big(&mirrored, right, 5.0), "the selection keeps its dot");
    assert!(big(&mirrored, left, 3.5), "its image gets a smaller one");

    // An edge: the image is a thinner line than the selection.
    let mut h = in_mode(Key::Num3);
    let edge = (right, DVec3::new(1.0, 1.0, -1.0));
    select_edges(&mut h, &[edge]);
    let drawn = segments(&paint_with(&context(&h), SelectMode::Edge, Some(Axis::X)));
    let widths = |w: f32| drawn.iter().filter(|&&(_, width)| width == w).count();
    assert_eq!(widths(3.0), 1, "the selected edge");
    assert_eq!(widths(2.0), 1, "its image");
}
