//! Transform gizmos (move / rotate / scale): where their handles are on screen, which one is
//! under the pointer, and the transform a drag produces.
//!
//! The maths is pure (no egui state) so it can be tested without a window. Move and rotate use
//! world axes; scale uses the object's own axes. Transforms are expressed in the node's parent
//! space, so gizmos behave under rotated or scaled parents.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, vec2};
use glam::{DMat3, DMat4, DQuat, DVec3};
use space3d_core::{NodeId, Ray, Transform};

use super::view::ViewportView;
use crate::theme;

mod labels;
mod nudge;
mod speech;

pub(super) use nudge::{Handle, nudge};
pub(super) use speech::{announcement, spoken};

/// Gizmo size on screen, in points.
const SIZE_POINTS: f32 = 90.0;
/// Pointer distance (points) under which a handle counts as hovered.
const HIT_RADIUS: f32 = 8.0;
/// Extra width (points) of the dark halo under the handles in the high-contrast look.
const HALO_WIDTH: f32 = 3.0;
/// Segments of a rotation ring.
const RING_SEGMENTS: usize = 72;
/// A scale drag never shrinks below this factor (and never flips the object).
const MIN_SCALE_FACTOR: f64 = 1e-3;

/// What dragging a handle does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GizmoMode {
    /// Translate along a world axis.
    #[default]
    Move,
    /// Rotate around a world axis.
    Rotate,
    /// Scale along a local axis (Shift = uniform).
    Scale,
}

/// Selected node as the gizmo sees it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Target {
    pub id: NodeId,
    /// Local transform (with any live preview applied).
    pub local: Transform,
    /// World matrix of the node.
    pub world: DMat4,
    /// World matrix of its parent (identity for roots).
    pub parent_world: DMat4,
    /// When set, the gizmo drives the selected faces of the node's mesh: `local` is then their own
    /// frame (their centre, in the node's space) and `parent_world` is the node's world matrix.
    pub faces: bool,
}

/// Handles of one gizmo, in world space.
struct Frame {
    pivot: DVec3,
    axes: [DVec3; 3],
    size: f64,
}

/// Directions of the three handles: the world axes, or the object's own axes for scale.
fn axes_of(mode: GizmoMode, world: DMat4) -> [DVec3; 3] {
    match mode {
        GizmoMode::Scale => [world.x_axis, world.y_axis, world.z_axis]
            .map(|c| c.truncate().try_normalize().unwrap_or(DVec3::X)),
        _ => [DVec3::X, DVec3::Y, DVec3::Z],
    }
}

fn frame(view: &ViewportView, rect: Rect, mode: GizmoMode, world: DMat4) -> Frame {
    let pivot = world.w_axis.truncate();
    Frame {
        pivot,
        axes: axes_of(mode, world),
        size: view.world_size_of(pivot, rect, SIZE_POINTS),
    }
}

/// Screen polyline of one handle (`None` entries are points behind the camera).
fn handle_points(
    view: &ViewportView,
    rect: Rect,
    mode: GizmoMode,
    f: &Frame,
    axis: usize,
) -> Vec<Option<Pos2>> {
    if mode == GizmoMode::Rotate {
        let (u, v) = ring_basis(f.axes[axis]);
        (0..=RING_SEGMENTS)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / RING_SEGMENTS as f64;
                let p = f.pivot + (u * a.cos() + v * a.sin()) * f.size * 0.85;
                view.project(p, rect)
            })
            .collect()
    } else {
        [f.pivot, f.pivot + f.axes[axis] * f.size]
            .map(|p| view.project(p, rect))
            .to_vec()
    }
}

fn ring_basis(axis: DVec3) -> (DVec3, DVec3) {
    let u = axis.any_orthonormal_vector();
    (u, axis.cross(u))
}

fn segment_distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    let t = if len2 < 1e-6 {
        0.0
    } else {
        ((p - a).dot(ab) / len2).clamp(0.0, 1.0)
    };
    (a + ab * t - p).length()
}

/// The handle (0 = X, 1 = Y, 2 = Z) closest to `pointer` within [`HIT_RADIUS`].
pub(super) fn hit_test(
    view: &ViewportView,
    rect: Rect,
    mode: GizmoMode,
    target: &Target,
    pointer: Pos2,
) -> Option<usize> {
    let f = frame(view, rect, mode, target.world);
    let mut best: Option<(usize, f32)> = None;
    for axis in 0..3 {
        let points = handle_points(view, rect, mode, &f, axis);
        for pair in points.windows(2) {
            if let [Some(a), Some(b)] = pair {
                let d = segment_distance(pointer, *a, *b);
                if d <= HIT_RADIUS && best.is_none_or(|(_, bd)| d < bd) {
                    best = Some((axis, d));
                }
            }
        }
    }
    best.map(|(axis, _)| axis)
}

/// Draws the gizmo; `lit` is the hovered or dragged handle.
pub(super) fn draw(
    painter: &Painter,
    view: &ViewportView,
    rect: Rect,
    mode: GizmoMode,
    target: &Target,
    lit: Option<usize>,
) {
    let high_contrast = crate::appearance::high_contrast();
    draw_with(painter, (view, rect), (mode, target), lit, high_contrast);
}

/// [`draw`] for an explicit contrast setting. In high contrast the handles are lighter and
/// carry a dark halo, so they read on a dark and on a light background alike.
pub(super) fn draw_with(
    painter: &Painter,
    (view, rect): (&ViewportView, Rect),
    (mode, target): (GizmoMode, &Target),
    lit: Option<usize>,
    high_contrast: bool,
) {
    let f = frame(view, rect, mode, target.world);
    let painter = painter.with_clip_rect(rect);
    // Every halo first, then every handle: a halo never covers another handle.
    for halo in [true, false] {
        if halo && !high_contrast {
            continue;
        }
        for axis in 0..3 {
            let is_lit = lit == Some(axis);
            let (color, extra, outline) = match (halo, is_lit) {
                (true, _) => (
                    theme::GIZMO_HALO,
                    HALO_WIDTH,
                    Stroke::new(HALO_WIDTH, theme::GIZMO_HALO),
                ),
                (false, true) => (theme::GIZMO_ACTIVE, 0.0, Stroke::NONE),
                (false, false) => (
                    theme::axis_color_for(axis, high_contrast),
                    0.0,
                    Stroke::NONE,
                ),
            };
            let stroke = Stroke::new(if is_lit { 3.5 } else { 2.5 } + extra, color);
            let points = handle_points(view, rect, mode, &f, axis);
            for pair in points.windows(2) {
                if let [Some(a), Some(b)] = pair {
                    painter.line_segment([*a, *b], stroke);
                }
            }
            if mode != GizmoMode::Rotate
                && let Some(&Some(tip)) = points.last()
            {
                let from = points[0].unwrap_or(tip);
                painter.add(tip_shape(mode, from, tip, color, outline));
            }
            if !halo && let Some(at) = labels::anchor(view, rect, mode, &f, axis) {
                labels::draw(&painter, at, axis, color);
            }
        }
    }
    if let Some(centre) = view.project(f.pivot, rect) {
        painter.circle_filled(centre, 3.0, theme::scene().text);
    }
}

/// Arrow head (move) or square (scale) at the end of an axis.
fn tip_shape(mode: GizmoMode, from: Pos2, tip: Pos2, color: Color32, outline: Stroke) -> Shape {
    if mode == GizmoMode::Scale {
        return Shape::Rect(egui::epaint::RectShape::new(
            egui::Rect::from_center_size(tip, vec2(9.0, 9.0)),
            1.0,
            color,
            outline,
            StrokeKind::Middle,
        ));
    }
    let dir = (tip - from).normalized();
    let dir = if dir.is_finite() {
        dir
    } else {
        vec2(0.0, -1.0)
    };
    let side = vec2(-dir.y, dir.x);
    Shape::convex_polygon(
        vec![tip + dir * 12.0, tip + side * 5.0, tip - side * 5.0],
        color,
        outline,
    )
}

/// Where the letter of `axis` is drawn (test hook for the label placement).
#[cfg(test)]
pub(super) fn label_anchor(
    view: &ViewportView,
    rect: Rect,
    mode: GizmoMode,
    target: &Target,
    axis: usize,
) -> Option<Pos2> {
    let f = frame(view, rect, mode, target.world);
    labels::anchor(view, rect, mode, &f, axis)
}

/// A gizmo drag in progress.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Drag {
    pub node: NodeId,
    /// The selected faces are being moved instead of the whole node.
    pub faces: bool,
    mode: GizmoMode,
    axis: usize,
    /// Local transform when the drag started.
    pub start: Transform,
    parent_world: DMat4,
    pivot: DVec3,
    dir: DVec3,
    /// Axis distance / ring angle of the pointer when the drag started.
    start_value: f64,
}

impl Drag {
    /// Index of the dragged handle (0 = X, 1 = Y, 2 = Z).
    pub(super) fn axis(&self) -> usize {
        self.axis
    }
}

/// Parameter `s` of the point `pivot + dir * s` closest to the ray (`None` if parallel).
fn axis_param(pivot: DVec3, dir: DVec3, ray: Ray) -> Option<f64> {
    let b = dir.dot(ray.dir);
    let c = ray.dir.dot(ray.dir);
    let w = pivot - ray.origin;
    let (d, e) = (dir.dot(w), ray.dir.dot(w));
    let denom = c - b * b;
    (denom.abs() > 1e-9).then(|| (b * e - c * d) / denom)
}

/// Angle of the ray's hit on the plane through `pivot` with normal `dir`, around `dir`.
fn ring_angle(pivot: DVec3, dir: DVec3, ray: Ray) -> Option<f64> {
    let denom = dir.dot(ray.dir);
    if denom.abs() < 1e-6 {
        return None;
    }
    let t = dir.dot(pivot - ray.origin) / denom;
    if t <= 0.0 {
        return None;
    }
    let offset = ray.origin + ray.dir * t - pivot;
    let (u, v) = ring_basis(dir);
    Some(offset.dot(v).atan2(offset.dot(u)))
}

/// Starts dragging `axis`, with the pointer's press position given as a world ray.
pub(super) fn begin(
    view: &ViewportView,
    rect: Rect,
    mode: GizmoMode,
    target: &Target,
    axis: usize,
    press: Ray,
) -> Option<Drag> {
    let f = frame(view, rect, mode, target.world);
    let dir = f.axes[axis];
    let raw = match mode {
        GizmoMode::Rotate => ring_angle(f.pivot, dir, press)?,
        _ => axis_param(f.pivot, dir, press)?,
    };
    // Grabbing a scale handle next to the pivot would make the factor explode.
    let start_value = if mode == GizmoMode::Scale {
        raw.signum() * raw.abs().max(f.size * 0.25)
    } else {
        raw
    };
    Some(Drag {
        node: target.id,
        faces: target.faces,
        mode,
        axis,
        start: target.local,
        parent_world: target.parent_world,
        pivot: f.pivot,
        dir,
        start_value,
    })
}

/// Local rotation of a world matrix (scale removed).
fn rotation_of(m: DMat4) -> DQuat {
    let cols =
        [m.x_axis, m.y_axis, m.z_axis].map(|c| c.truncate().try_normalize().unwrap_or(DVec3::X));
    DQuat::from_mat3(&DMat3::from_cols(cols[0], cols[1], cols[2])).normalize()
}

/// Transform (in the parent's space) for the pointer now being at `ray`; `None` when the ray
/// cannot be resolved (parallel to the handle) or the result is not finite.
pub(super) fn update(drag: &Drag, ray: Ray, uniform: bool) -> Option<Transform> {
    let mut out = drag.start;
    match drag.mode {
        GizmoMode::Move => {
            let s = axis_param(drag.pivot, drag.dir, ray)?;
            let world = drag.pivot + drag.dir * (s - drag.start_value);
            out.translation = drag.parent_world.inverse().transform_point3(world);
        }
        GizmoMode::Scale => {
            let s = axis_param(drag.pivot, drag.dir, ray)?;
            let factor = (s / drag.start_value).max(MIN_SCALE_FACTOR);
            if uniform {
                out.scale *= factor;
            } else {
                out.scale[drag.axis] *= factor;
            }
        }
        GizmoMode::Rotate => {
            let angle = ring_angle(drag.pivot, drag.dir, ray)?;
            let mut delta = angle - drag.start_value;
            delta = (delta + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
                - std::f64::consts::PI;
            let world_turn = DQuat::from_axis_angle(drag.dir, delta);
            let parent = rotation_of(drag.parent_world);
            out.rotation =
                (parent.inverse() * world_turn * parent * drag.start.rotation).normalize();
        }
    }
    let finite = out.translation.is_finite() && out.scale.is_finite() && out.rotation.is_finite();
    finite.then_some(out)
}

/// Pixel position helper for tests and the panel: the middle of a handle.
#[cfg(test)]
pub(super) fn handle_middle(
    view: &ViewportView,
    rect: Rect,
    mode: GizmoMode,
    target: &Target,
    axis: usize,
) -> Pos2 {
    let f = frame(view, rect, mode, target.world);
    let points = handle_points(view, rect, mode, &f, axis);
    let visible: Vec<Pos2> = points.into_iter().flatten().collect();
    if mode == GizmoMode::Rotate {
        visible[visible.len() / 8] // 45 degrees: away from where rings cross
    } else {
        egui::pos2(
            (visible[0].x + visible[1].x) * 0.5,
            (visible[0].y + visible[1].y) * 0.5,
        )
    }
}
