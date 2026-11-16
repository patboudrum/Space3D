//! The controls of a split-toning node.

use egui::{Slider, Ui};
use space3d_compositor::NodeKind;

use super::glare::{row, tint_button};
use crate::strings::CompositeText;

/// Height of the controls: two colours and two sliders.
pub(super) const BODY_HEIGHT: f32 = 4.0 * 30.0;

/// The controls of `kind`, which must be a split-toning node.
pub(super) fn edit(ui: &mut Ui, kind: &mut NodeKind) {
    let NodeKind::SplitTone {
        shadows,
        highlights,
        balance,
        strength,
    } = kind
    else {
        return;
    };
    row(ui, CompositeText::Shadows, |ui| tint_button(ui, shadows));
    row(ui, CompositeText::Highlights, |ui| {
        tint_button(ui, highlights);
    });
    row(ui, CompositeText::Balance, |ui| {
        ui.add(Slider::new(balance, -1.0..=1.0));
    });
    row(ui, CompositeText::Strength, |ui| {
        ui.add(Slider::new(strength, 0.0..=1.0));
    });
}
