//! Gizmo steps from the keyboard (E9.6h): the same transforms a drag gives, for a fixed amount
//! along one handle, so the gizmo can be used without a pointer.

use glam::{DQuat, DVec3};
use space3d_core::Transform;

use super::{GizmoMode, MIN_SCALE_FACTOR, Target, axes_of, rotation_of};

/// Translation of one step, in world units (Shift = [`COARSE`] times more).
pub(in crate::viewport) const MOVE_STEP: f64 = 0.1;
/// Rotation of one step, in degrees.
pub(in crate::viewport) const ROTATE_STEP: f64 = 5.0;
/// Scale factor of one step (the opposite direction divides by it).
pub(in crate::viewport) const SCALE_STEP: f64 = 1.1;
/// How much a step grows with Shift: ×10 for moves, ×9 for turns (45°), and the scale factor to
/// the power 5 (≈ 1.61).
pub(in crate::viewport) const COARSE_MOVE: f64 = 10.0;
const COARSE_ROTATE: f64 = 9.0;
const COARSE_SCALE: i32 = 5;

/// What a step acts on: one handle, or (scale only) the whole object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::viewport) enum Handle {
    /// Handle 0 = X, 1 = Y, 2 = Z.
    Axis(usize),
    /// All three axes together (scale).
    Uniform,
}

/// The size of one step with `mode`: world units, degrees, or the scale factor (>= 1).
pub(in crate::viewport) fn step_size(mode: GizmoMode, coarse: bool) -> f64 {
    match (mode, coarse) {
        (GizmoMode::Move, false) => MOVE_STEP,
        (GizmoMode::Move, true) => MOVE_STEP * COARSE_MOVE,
        (GizmoMode::Rotate, false) => ROTATE_STEP,
        (GizmoMode::Rotate, true) => ROTATE_STEP * COARSE_ROTATE,
        (GizmoMode::Scale, false) => SCALE_STEP,
        (GizmoMode::Scale, true) => SCALE_STEP.powi(COARSE_SCALE),
    }
}

/// The transform of `target` after one step of `forward` (or backward) with `mode`, in the same
/// space a drag result is in. `None` for a uniform step outside scale, or a non-finite result.
pub(in crate::viewport) fn nudge(
    mode: GizmoMode,
    target: &Target,
    handle: Handle,
    forward: bool,
    coarse: bool,
) -> Option<Transform> {
    let sign = if forward { 1.0 } else { -1.0 };
    let mut out = target.local;
    let pivot = target.world.w_axis.truncate();
    let axis = match handle {
        Handle::Axis(a) if a < 3 => Some(a),
        Handle::Axis(_) => return None,
        Handle::Uniform => None,
    };
    match (mode, axis) {
        (GizmoMode::Move, Some(a)) => {
            let step = step_size(mode, coarse);
            let world = pivot + axes_of(mode, target.world)[a] * step * sign;
            out.translation = target.parent_world.inverse().transform_point3(world);
        }
        (GizmoMode::Rotate, Some(a)) => {
            let step = step_size(mode, coarse);
            let turn =
                DQuat::from_axis_angle(axes_of(mode, target.world)[a], (step * sign).to_radians());
            let parent = rotation_of(target.parent_world);
            out.rotation = (parent.inverse() * turn * parent * target.local.rotation).normalize();
        }
        (GizmoMode::Scale, axis) => {
            let factor = step_size(mode, coarse).powf(sign).max(MIN_SCALE_FACTOR);
            match axis {
                Some(a) => out.scale[a] *= factor,
                None => out.scale *= DVec3::splat(factor),
            }
        }
        _ => return None,
    }
    let finite = out.translation.is_finite() && out.scale.is_finite() && out.rotation.is_finite();
    finite.then_some(out)
}
