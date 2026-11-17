//! The controls of the painting node.

use egui::{Slider, Ui};
use space3d_compositor::{MAX_PAINT_FLATNESS, MAX_PAINT_RADIUS, NodeKind};

use super::glare::row;
use crate::strings::CompositeText;

const ROW: f32 = 30.0;

/// Height of the controls: the radius, the flatness and the strength.
pub(super) const BODY_HEIGHT: f32 = 3.0 * ROW;

/// The controls of `kind`, which must be a painting.
pub(super) fn edit(ui: &mut Ui, kind: &mut NodeKind) {
    let NodeKind::Paint {
        radius,
        flatness,
        strength,
    } = kind
    else {
        return;
    };
    row(ui, CompositeText::Radius, |ui| {
        ui.add(Slider::new(radius, 0.0..=MAX_PAINT_RADIUS))
            .on_hover_text(crate::strings::composite(CompositeText::PaintHint));
    });
    row(ui, CompositeText::PaintFlatness, |ui| {
        ui.add(Slider::new(flatness, 0.0..=MAX_PAINT_FLATNESS))
            .on_hover_text(crate::strings::composite(CompositeText::PaintFlatnessHint));
    });
    row(ui, CompositeText::Strength, |ui| {
        ui.add(Slider::new(strength, 0.0..=1.0));
    });
}
