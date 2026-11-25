//! What a screen reader is told about the gizmo (E9.6m): its name, one line per handle with the
//! value it holds and the keys that drive it, and the sentence said after a keyboard step.
//! Pure text (no egui state), so it is tested without a window.

use glam::EulerRot;
use space3d_core::Transform;

use super::nudge::step_size;
use super::{GizmoMode, Handle, Target};
use crate::strings::{self, GizmoValue};

const AXES: [&str; 3] = ["X", "Y", "Z"];
/// Key names (message suffixes) of the "more" and "less" step of each handle.
const AXIS_KEYS: [(&str, &str); 3] = [("right", "left"), ("up", "down"), ("page-up", "page-down")];

/// One handle as a screen reader meets it.
pub(in crate::viewport) struct SpokenHandle {
    /// Its name, with its value when the gizmo drives a whole object.
    pub label: String,
    /// The keys that drive it and by how much.
    pub keys: String,
}

/// The gizmo as a screen reader meets it.
pub(in crate::viewport) struct Spoken {
    pub name: String,
    pub handles: Vec<SpokenHandle>,
}

fn kind_of(mode: GizmoMode) -> GizmoValue {
    match mode {
        GizmoMode::Move => GizmoValue::Position,
        GizmoMode::Rotate => GizmoValue::Rotation,
        GizmoMode::Scale => GizmoValue::Scale,
    }
}

fn tool_name(mode: GizmoMode) -> String {
    match mode {
        GizmoMode::Move => strings::tool_move(),
        GizmoMode::Rotate => strings::tool_rotate(),
        GizmoMode::Scale => strings::tool_scale(),
    }
}

/// The three numbers a tool shows, as spoken: position, rotation in degrees, scale.
fn values(mode: GizmoMode, t: &Transform) -> [String; 3] {
    match mode {
        GizmoMode::Move => t.translation.to_array().map(|v| strings::number(v, 2)),
        GizmoMode::Rotate => {
            let (x, y, z) = t.rotation.to_euler(EulerRot::XYZ);
            [x, y, z].map(|r| format!("{}°", strings::number(r.to_degrees(), 1)))
        }
        GizmoMode::Scale => t.scale.to_array().map(|v| strings::number(v, 2)),
    }
}

/// A step's size as said: "+0,1", "-5°", "×1,10" or "÷1,10".
fn amount(mode: GizmoMode, forward: bool, coarse: bool) -> String {
    let step = step_size(mode, coarse);
    let sign = if forward { "+" } else { "-" };
    match mode {
        GizmoMode::Move => format!("{sign}{}", strings::number(step, 1)),
        GizmoMode::Rotate => format!("{sign}{}°", strings::number(step, 0)),
        GizmoMode::Scale => {
            let sign = if forward { "×" } else { "÷" };
            format!("{sign}{}", strings::number(step, 2))
        }
    }
}

/// The gizmo of `target` (named after `object`): one entry per handle, and a fourth for the three
/// axes together with the scale tool. Values are left out when it drives faces, edges or
/// vertices, since `target.local` is then only the frame of the selection.
pub(in crate::viewport) fn spoken(mode: GizmoMode, target: &Target, object: &str) -> Spoken {
    let kind = kind_of(mode);
    let shown = (!target.faces).then(|| values(mode, &target.local));
    let mut handles: Vec<SpokenHandle> = (0..3)
        .map(|a| {
            let value = shown.as_ref().map(|v| (kind, v[a].as_str()));
            let (plus, minus) = AXIS_KEYS[a];
            SpokenHandle {
                label: strings::gizmo_handle(AXES[a], value),
                keys: strings::gizmo_keys(
                    &strings::gizmo_key(plus),
                    &amount(mode, true, false),
                    &strings::gizmo_key(minus),
                    &amount(mode, false, false),
                ),
            }
        })
        .collect();
    if mode == GizmoMode::Scale {
        handles.push(SpokenHandle {
            label: strings::gizmo_handle_all(shown.as_ref().map(|v| v.join(" ; ")).as_deref()),
            keys: strings::gizmo_keys(
                &strings::gizmo_key("home"),
                &amount(mode, true, false),
                &strings::gizmo_key("end"),
                &amount(mode, false, false),
            ),
        });
    }
    Spoken {
        name: strings::gizmo_name(&tool_name(mode), object, target.faces),
        handles,
    }
}

/// The sentence said after a keyboard step of `handle` that left `to` as the new transform:
/// what was done, then (for an object) the three values it now has.
pub(in crate::viewport) fn announcement(
    mode: GizmoMode,
    handle: Handle,
    (forward, coarse, faces): (bool, bool, bool),
    to: &Transform,
) -> String {
    let axis = match handle {
        Handle::Axis(a) => AXES.get(a).copied(),
        Handle::Uniform => None,
    };
    let did = strings::gizmo_did(kind_of(mode), axis, &amount(mode, forward, coarse));
    let state = (!faces).then(|| {
        let [x, y, z] = values(mode, to);
        strings::gizmo_values(kind_of(mode), [&x, &y, &z])
    });
    strings::gizmo_said(&did, state.as_deref())
}
