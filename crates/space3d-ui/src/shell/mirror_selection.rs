//! Modeling symmetry and the selection: the mirror image of a selected element is shown as
//! selected, and a click on that image acts on the element it mirrors (so a pair is never selected
//! on both sides, which would make a gizmo move each side by the same transform).

use space3d_core::{
    Axis, Element, ElementSelection, NodeId, Scene, mirrored_elements, mirrored_faces,
};

/// The faces to highlight in the second tint: the mirror images of the selected `faces` that are
/// not themselves selected (a face on the plane is its own image, and shows as selected).
pub(super) fn mirror_images(
    scene: &Scene,
    node: Option<NodeId>,
    faces: &[u32],
    axis: Option<Axis>,
) -> Vec<u32> {
    let Some(node) = node.filter(|_| !faces.is_empty()) else {
        return Vec::new();
    };
    mirrored_faces(scene, node, faces, axis)
        .map(|both| both.into_iter().filter(|f| !faces.contains(f)).collect())
        .unwrap_or_default()
}

/// The face a ctrl-click on `clicked` toggles: `clicked`, unless it is the (unselected) mirror image
/// of a selected face, which is then the one to toggle (the image looks selected, so the click
/// takes it off).
pub(super) fn toggled_face(
    scene: &Scene,
    node: NodeId,
    faces: &[u32],
    clicked: u32,
    axis: Option<Axis>,
) -> u32 {
    if faces.contains(&clicked) {
        return clicked;
    }
    mirrored_faces(scene, node, &[clicked], axis)
        .ok()
        .and_then(|both| both.into_iter().skip(1).find(|f| faces.contains(f)))
        .unwrap_or(clicked)
}

/// The edge or vertex a ctrl-click on `clicked` toggles (see [`toggled_face`]).
pub(super) fn toggled_element(
    scene: &Scene,
    node: NodeId,
    selected: &ElementSelection,
    clicked: Element,
    axis: Option<Axis>,
) -> Element {
    let held = match clicked {
        Element::Edge(e) => selected.edges.contains(&e),
        Element::Vertex(v) => selected.vertices.contains(&v),
    };
    if held || selected.node != Some(node) {
        return clicked;
    }
    let mut one = ElementSelection::default();
    one.set(node, clicked);
    let Ok(both) = mirrored_elements(scene, node, &one, axis) else {
        return clicked;
    };
    match clicked {
        Element::Edge(_) => both
            .edges
            .into_iter()
            .skip(1)
            .find(|e| selected.edges.contains(e))
            .map(Element::Edge),
        Element::Vertex(_) => both
            .vertices
            .into_iter()
            .skip(1)
            .find(|v| selected.vertices.contains(v))
            .map(Element::Vertex),
    }
    .unwrap_or(clicked)
}
