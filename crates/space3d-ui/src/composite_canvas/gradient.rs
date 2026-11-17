//! The controls of a gradient node.

use egui::{Checkbox, ComboBox, DragValue, Slider, Ui};
use space3d_compositor::{
    GradientShape, MAX_GRADIENT_LENGTH, MIN_GRADIENT_LENGTH, NodeId, NodeKind,
};

use super::glare::{row, tint_button};
use crate::strings::{self, CompositeText};

const ROW: f32 = 30.0;

/// Height of the controls: the shape, the centre, the length, then the angle (linear only), the
/// two colours (not for a mask) and the line of switches.
pub(super) fn body_height(kind: &NodeKind) -> f32 {
    let NodeKind::Gradient { shape, mask, .. } = kind else {
        return 0.0;
    };
    let mut rows = 4.0;
    if *shape == GradientShape::Linear {
        rows += 1.0;
    }
    if !*mask {
        rows += 2.0;
    }
    rows * ROW
}

/// The controls of `kind`, which must be a gradient.
pub(super) fn edit(ui: &mut Ui, id: NodeId, kind: &mut NodeKind) {
    let NodeKind::Gradient {
        shape,
        angle,
        center,
        length,
        start,
        end,
        mask,
        invert,
    } = kind
    else {
        return;
    };
    row(ui, CompositeText::GradientShape, |ui| {
        ComboBox::from_id_salt(("composite-gradient-shape", id.0))
            .selected_text(strings::gradient_shape(*shape))
            .show_ui(ui, |ui| {
                for s in GradientShape::ALL {
                    ui.selectable_value(shape, s, strings::gradient_shape(s));
                }
            });
    });
    if *shape == GradientShape::Linear {
        row(ui, CompositeText::Angle, |ui| {
            ui.add(Slider::new(angle, -180.0..=180.0));
        });
    }
    row(ui, CompositeText::GradientCenter, |ui| {
        for share in center.iter_mut() {
            ui.add(DragValue::new(share).speed(0.005).range(-1.0..=2.0));
        }
    });
    row(ui, CompositeText::GradientLength, |ui| {
        ui.add(Slider::new(length, MIN_GRADIENT_LENGTH..=MAX_GRADIENT_LENGTH).logarithmic(true));
    });
    if !*mask {
        row(ui, CompositeText::GradientStart, |ui| {
            tint_button(ui, start)
        });
        row(ui, CompositeText::GradientEnd, |ui| tint_button(ui, end));
    }
    ui.horizontal(|ui| {
        ui.add(Checkbox::new(
            mask,
            strings::composite(CompositeText::GradientMask),
        ))
        .on_hover_text(strings::composite(CompositeText::GradientMaskHint));
        ui.add(Checkbox::new(
            invert,
            strings::composite(CompositeText::MaskInvert),
        ));
    });
}
