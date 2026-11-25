//! The fields of an array modifier card: count, offsets, and the per-copy turn (radial arrays).

use egui::{ComboBox, DragValue, Ui};
use glam::DVec3;
use space3d_core::{ArrayParams, Axis, MAX_ARRAY_ANGLE, MAX_ARRAY_COUNT};

use super::{Outcome, axis_name};
use crate::strings::{self, PropText};
use crate::theme;

pub(super) fn fields(ui: &mut Ui, index: usize, p: &mut ArrayParams, out: &mut Outcome) {
    ui.horizontal(|ui| {
        ui.label(strings::properties(PropText::Count));
        let field = ui.add(DragValue::new(&mut p.count).range(1..=MAX_ARRAY_COUNT));
        out.field(format!("count-{index}"), &field);
    });
    offset_row(
        ui,
        ("relative", index),
        PropText::Relative,
        PropText::RelativeHint,
        &mut p.relative,
        out,
    );
    offset_row(
        ui,
        ("constant", index),
        PropText::Constant,
        PropText::ConstantHint,
        &mut p.constant,
        out,
    );
    rotation_rows(ui, index, p, out);
    merge_rows(ui, index, p, out);
}

/// Weld the copies where they touch: a checkbox and the welding distance.
fn merge_rows(ui: &mut Ui, index: usize, p: &mut ArrayParams, out: &mut Outcome) {
    let merge = ui
        .checkbox(&mut p.merge, strings::properties(PropText::MergeCopies))
        .on_hover_text(strings::properties(PropText::MergeCopiesHint));
    out.mark(format!("merge-{index}"), &merge);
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
            out.field(format!("array-distance-{index}"), &field);
        });
    });
}

/// The turn between two copies: axis, angle, a "full circle" shortcut, and the pivot.
fn rotation_rows(ui: &mut Ui, index: usize, p: &mut ArrayParams, out: &mut Outcome) {
    ui.horizontal(|ui| {
        ui.label(strings::properties(PropText::Rotation))
            .on_hover_text(strings::properties(PropText::RotationHint));
        let before = p.rotation_axis;
        ComboBox::from_id_salt(("array-axis", index))
            .width(48.0)
            .selected_text(axis_name(p.rotation_axis))
            .show_ui(ui, |ui| {
                for axis in Axis::ALL {
                    ui.selectable_value(&mut p.rotation_axis, axis, axis_name(axis));
                }
            });
        out.commit |= p.rotation_axis != before;
        let field = ui.add(
            DragValue::new(&mut p.angle)
                .speed(0.5)
                .fixed_decimals(1)
                .suffix("\u{b0}")
                .range(-MAX_ARRAY_ANGLE..=MAX_ARRAY_ANGLE),
        );
        out.field(format!("angle-{index}"), &field);
        let circle = ui
            .button(strings::properties(PropText::FullCircle))
            .on_hover_text(strings::properties(PropText::FullCircleHint));
        out.mark(format!("circle-{index}"), &circle);
        if circle.clicked() {
            let angle = full_circle_angle(p.count);
            out.commit |= p.angle != angle;
            p.angle = angle;
        }
    });
    offset_row(
        ui,
        ("pivot", index),
        PropText::Pivot,
        PropText::PivotHint,
        &mut p.pivot,
        out,
    );
}

/// The turn that spreads `count` copies over a full circle (a ring, no copy on top of another).
pub(super) fn full_circle_angle(count: u32) -> f64 {
    360.0 / f64::from(count.max(1))
}

pub(super) fn offset_row(
    ui: &mut Ui,
    (name, index): (&str, usize),
    label: PropText,
    hint: PropText,
    v: &mut DVec3,
    out: &mut Outcome,
) {
    ui.horizontal(|ui| {
        let caption = strings::properties(label);
        ui.label(&caption).on_hover_text(strings::properties(hint));
        for (axis, value, color) in [
            ("x", &mut v.x, theme::axis_color(0)),
            ("y", &mut v.y, theme::axis_color(1)),
            ("z", &mut v.z, theme::axis_color(2)),
        ] {
            let field = ui.add(
                DragValue::new(value)
                    .speed(0.01)
                    .fixed_decimals(2)
                    .range(-1000.0..=1000.0),
            );
            // The underline is for the eyes; a screen reader gets the axis by name.
            let spoken = strings::axis_field(&caption, &axis.to_uppercase());
            field.ctx.accesskit_node_builder(field.id, |node| {
                node.set_label(spoken);
            });
            // A thin axis-coloured underline tells X / Y / Z apart without labels.
            let r = field.rect;
            ui.painter()
                .hline(r.x_range(), r.bottom(), egui::Stroke::new(1.5, color));
            out.field(format!("{name}-{axis}-{index}"), &field);
        }
    });
}
