//! The fields of a mirror modifier card: plane orientation, its position, and welding.
//!
//! The plane is perpendicular to an axis or, in "free" mode, to any direction. It can be put on
//! another object: "Center on object" reads that object's origin in the local space of the
//! mirrored one *once* and stores the distance along the normal (ADR-0130); "Plane of object"
//! also takes the normal from one of that object's axes (ADR-0131). Neither follows the object;
//! "Follow object" (`mirror_link`, ADR-0132) does.

use egui::{ComboBox, DragValue, Ui};
use glam::DVec3;
use space3d_core::{Axis, ClipSide, MirrorParams, NodeId, Scene};

use super::array::offset_row;
use super::mirror_link::{follow_row, object_axis_menu};
use super::{Outcome, axis_name};
use crate::strings::{self, PropText};

/// The reach of the plane position field (local units).
const OFFSET_RANGE: f64 = 1_000_000.0;

/// A free normal shorter than this is refused by the fields (it would not give a direction).
const MIN_FREE_NORMAL: f64 = 1e-3;

pub(super) fn fields(
    ui: &mut Ui,
    index: usize,
    (scene, node): (&Scene, NodeId),
    p: &mut MirrorParams,
    out: &mut Outcome,
) {
    follow_row(ui, index, (scene, node), p, out);
    // A followed plane is set by the object, not by hand: these would be overwritten.
    ui.add_enabled_ui(p.link.is_none(), |ui| {
        orientation_rows(ui, index, p, out);
        plane_row(ui, index, (scene, node), p, out);
    });
    clip_row(ui, index, p, out);
    let merge = ui
        .checkbox(&mut p.merge, strings::properties(PropText::Merge))
        .on_hover_text(strings::properties(PropText::MergeHint));
    out.commit |= merge.changed();
    ui.add_enabled_ui(p.merge, |ui| {
        ui.horizontal(|ui| {
            ui.label(strings::properties(PropText::MergeDistance));
            let field = ui.add(
                DragValue::new(&mut p.merge_distance)
                    .speed(0.0005)
                    .fixed_decimals(4)
                    .range(0.0..=1000.0),
            );
            out.field(format!("distance-{index}"), &field);
        });
    });
}

/// "Clip": which side of the plane is kept when the object is cut before being mirrored.
fn clip_row(ui: &mut Ui, index: usize, p: &mut MirrorParams, out: &mut Outcome) {
    let name = |side| {
        strings::properties(match side {
            ClipSide::Off => PropText::ClipOff,
            ClipSide::Positive => PropText::ClipPositive,
            ClipSide::Negative => PropText::ClipNegative,
        })
    };
    ui.horizontal(|ui| {
        ui.label(strings::properties(PropText::Clip))
            .on_hover_text(strings::properties(PropText::ClipHint));
        let before = p.clip;
        let combo = ComboBox::from_id_salt(("mirror-clip", index))
            .selected_text(name(p.clip))
            .show_ui(ui, |ui| {
                for side in ClipSide::ALL {
                    let item = ui.selectable_label(p.clip == side, name(side));
                    out.mark(format!("clip-{index}-{}", side.id()), &item);
                    if item.clicked() {
                        p.clip = side;
                    }
                }
            });
        out.mark(format!("clip-{index}"), &combo.response);
        out.commit |= p.clip != before;
    });
}

/// The plane's orientation: an axis or "Free", and the normal when free.
fn orientation_rows(ui: &mut Ui, index: usize, p: &mut MirrorParams, out: &mut Outcome) {
    ui.horizontal(|ui| {
        ui.label(strings::properties(PropText::Axis));
        let before = (p.axis, p.normal);
        let shown = match p.normal {
            Some(_) => strings::properties(PropText::AxisFree),
            None => axis_name(p.axis).to_owned(),
        };
        let combo = ComboBox::from_id_salt(("mirror-axis", index))
            .width(64.0)
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for axis in Axis::ALL {
                    let chosen = p.normal.is_none() && p.axis == axis;
                    let item = ui.selectable_label(chosen, axis_name(axis));
                    out.mark(format!("axis-{index}-{}", axis.id()), &item);
                    if item.clicked() {
                        p.axis = axis;
                        p.normal = None;
                    }
                }
                let free = ui
                    .selectable_label(p.normal.is_some(), strings::properties(PropText::AxisFree));
                out.mark(format!("free-{index}"), &free);
                if free.clicked() && p.normal.is_none() {
                    p.normal = Some(p.axis.unit());
                }
            });
        out.mark(format!("axis-{index}"), &combo.response);
        out.commit |= (p.axis, p.normal) != before;
    });
    if let Some(normal) = &mut p.normal {
        let before = *normal;
        offset_row(
            ui,
            ("normal", index),
            PropText::Normal,
            PropText::NormalHint,
            normal,
            out,
        );
        *normal = keep_direction(before, *normal);
    }
}

/// `after`, unless it is too short to be a direction: then the last good one.
pub(super) fn keep_direction(before: DVec3, after: DVec3) -> DVec3 {
    if after.length() < MIN_FREE_NORMAL {
        before
    } else {
        after
    }
}

/// The unit normal of the plane (the axis, or the normalised free normal).
pub(super) fn plane_normal(p: &MirrorParams) -> DVec3 {
    p.normal.map_or_else(|| p.axis.unit(), DVec3::normalize)
}

/// Where the plane cuts its normal, and the shortcuts to take it from another object.
fn plane_row(
    ui: &mut Ui,
    index: usize,
    (scene, node): (&Scene, NodeId),
    p: &mut MirrorParams,
    out: &mut Outcome,
) {
    ui.horizontal(|ui| {
        ui.label(strings::properties(PropText::PlaneOffset))
            .on_hover_text(strings::properties(PropText::PlaneOffsetHint));
        let field = ui.add(
            DragValue::new(&mut p.offset)
                .speed(0.01)
                .fixed_decimals(3)
                .range(-OFFSET_RANGE..=OFFSET_RANGE),
        );
        out.field(format!("offset-{index}"), &field);
        let menu = ui
            .menu_button(strings::properties(PropText::CenterOnObject), |ui| {
                let others = other_objects(scene, node);
                if others.is_empty() {
                    ui.label(strings::properties(PropText::NoOtherObject));
                }
                for (id, label) in others {
                    let item = ui.button(label);
                    out.mark(format!("center-{index}-{}", id.raw()), &item);
                    if item.clicked() {
                        if let Some(at) = scene.origin_in_local_space(node, id) {
                            let offset = at.dot(plane_normal(p));
                            out.commit |= offset != p.offset;
                            p.offset = offset;
                        }
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text(strings::properties(PropText::CenterOnObjectHint));
        out.mark(format!("center-{index}"), &menu);
    });
    plane_of_object_menu(ui, index, (scene, node), p, out);
}

/// Every object but `node`, in outliner order, with a label that tells namesakes apart.
pub(super) fn other_objects(scene: &Scene, node: NodeId) -> Vec<(NodeId, String)> {
    let others: Vec<_> = scene
        .walk()
        .into_iter()
        .filter(|(id, _)| *id != node)
        .filter_map(|(id, _)| scene.node(id))
        .collect();
    others
        .iter()
        .map(|n| {
            let twins = others.iter().filter(|o| o.name == n.name).count();
            let label = if twins > 1 {
                format!("{} #{}", n.name, n.id.raw())
            } else {
                n.name.clone()
            };
            (n.id, label)
        })
        .collect()
}

/// "Plane of object": for every other object, one button per local axis; the plane then goes
/// through that object's origin, perpendicular to the chosen axis (taken now, no live link: see
/// `mirror_link` for that).
fn plane_of_object_menu(
    ui: &mut Ui,
    index: usize,
    (scene, node): (&Scene, NodeId),
    p: &mut MirrorParams,
    out: &mut Outcome,
) {
    object_axis_menu(
        ui,
        (
            PropText::PlaneOfObject,
            PropText::PlaneOfObjectHint,
            "plane",
        ),
        (index, scene, node),
        out,
        |object, axis| {
            let Some((normal, distance)) = scene.plane_in_local_space(node, object, axis) else {
                return false;
            };
            let changed = p.normal != Some(normal) || p.offset != distance;
            p.normal = Some(normal);
            p.offset = distance;
            changed
        },
    );
}
