//! Axis letters of the gizmo, so the axes are told apart without relying on colour (E9.6g).
//!
//! Red / green / blue alone are unreadable for colour-blind users and in high contrast, so each
//! handle also carries a letter (X, Y, Z) on a dark plate, placed past the tip of the arrow or
//! square, or on the ring for rotation.

use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Stroke, StrokeKind, TextStyle, vec2};
use glam::DVec3;

use super::{Frame, GizmoMode, handle_points};
use crate::theme;
use crate::viewport::view::ViewportView;

/// Letters of the three axes, in handle order.
pub(super) const LETTERS: [&str; 3] = ["X", "Y", "Z"];
/// Distance (points) from the tip of an arrow to the centre of its letter.
const ARROW_OFFSET: f32 = 24.0;
/// Same for the square at the end of a scale handle.
const SQUARE_OFFSET: f32 = 17.0;
/// Fraction of the gizmo size where the letter sits on a rotation ring (a hair outside it).
const RING_RADIUS: f64 = 0.85;

/// Screen position of the letter of `axis`, or `None` when its anchor is behind the camera.
pub(super) fn anchor(
    view: &ViewportView,
    rect: Rect,
    mode: GizmoMode,
    f: &Frame,
    axis: usize,
) -> Option<Pos2> {
    if mode == GizmoMode::Rotate {
        // Halfway between the two other axes: the three rings cross at the axis directions, so
        // those spots are shared; this one belongs to a single ring.
        let (a, b) = (f.axes[(axis + 1) % 3], f.axes[(axis + 2) % 3]);
        let dir: DVec3 = (a + b).normalize_or_zero();
        return view.project(f.pivot + dir * f.size * RING_RADIUS, rect);
    }
    let points = handle_points(view, rect, mode, f, axis);
    let (Some(Some(from)), Some(Some(tip))) = (points.first(), points.last()) else {
        return None;
    };
    let dir = (*tip - *from).normalized();
    // Handle seen end-on: push the letter up so it does not hide the pivot.
    let dir = if dir.is_finite() {
        dir
    } else {
        vec2(0.0, -1.0)
    };
    let offset = if mode == GizmoMode::Scale {
        SQUARE_OFFSET
    } else {
        ARROW_OFFSET
    };
    Some(*tip + dir * offset)
}

/// Draws the letter of `axis` on a dark plate outlined in the axis (or active) colour.
pub(super) fn draw(painter: &Painter, at: Pos2, axis: usize, outline: Color32) {
    let font = TextStyle::Body.resolve(&painter.ctx().global_style());
    let galley = painter.layout_no_wrap(LETTERS[axis].to_owned(), font, theme::text());
    let plate = Rect::from_center_size(at, galley.size() + vec2(8.0, 4.0));
    painter.rect(
        plate,
        CornerRadius::same(3),
        theme::bg_deep().gamma_multiply(0.9),
        Stroke::new(1.0, outline),
        StrokeKind::Inside,
    );
    painter.galley(plate.center() - galley.size() / 2.0, galley, theme::text());
}
