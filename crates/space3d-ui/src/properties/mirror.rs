//! The fields of a mirror modifier card: axis, where the plane cuts it, and welding.
//!
//! The plane can be put on another object: "Center on object" reads that object's origin in the
//! local space of the mirrored one *once* and stores the coordinate along the axis (ADR-0130).

use egui::{ComboBox, DragValue, Ui};
use space3d_core::{Axis, MirrorParams, NodeId, Scene};

use super::{Outcome, axis_name};
use crate::strings::{self, PropText};

/// The reach of the plane position field (local units).
const OFFSET_RANGE: f64 = 1_000_000.0;

pub(super) fn fields(
    ui: &mut Ui,
    index: usize,
    (scene, node): (&Scene, NodeId),
    p: &mut MirrorParams,
    out: &mut Outcome,
) {
    ui.horizontal(|ui| {
        ui.label(strings::properties(PropText::Axis));
        let before = p.axis;
        ComboBox::from_id_salt(("mirror-axis", index))
            .width(48.0)
            .selected_text(axis_name(p.axis))
            .show_ui(ui, |ui| {
                for axis in Axis::ALL {
                    ui.selectable_value(&mut p.axis, axis, axis_name(axis));
                }
            });
        out.commit |= p.axis != before;
    });
    plane_row(ui, index, (scene, node), p, out);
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

/// Where the plane cuts the axis, and the shortcut to take it from another object.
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
                            let offset = at[p.axis as usize];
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
