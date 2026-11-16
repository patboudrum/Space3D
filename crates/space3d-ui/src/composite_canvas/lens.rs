//! The controls of the lens and film nodes: vignette, chromatic aberration, grain, sharpen.

use egui::{DragValue, Slider, Ui};
use space3d_compositor::{MAX_SHARPEN_RADIUS, NodeKind};

use super::glare::row;
use crate::strings::CompositeText;

const ROW: f32 = 30.0;

/// Height of the controls of a lens or film node (one row per setting).
pub(super) fn body_height(kind: &NodeKind) -> f32 {
    match kind {
        NodeKind::Vignette { .. } | NodeKind::Sharpen { .. } => 2.0 * ROW,
        NodeKind::Grain { .. } => 3.0 * ROW,
        _ => ROW,
    }
}

/// The controls of `kind`, which must be a lens or film node.
pub(super) fn edit(ui: &mut Ui, kind: &mut NodeKind) {
    match kind {
        NodeKind::Vignette { strength, radius } => {
            row(ui, CompositeText::Strength, |ui| {
                ui.add(Slider::new(strength, -4.0..=4.0));
            });
            row(ui, CompositeText::Radius, |ui| {
                ui.add(Slider::new(radius, 0.0..=1.0));
            });
        }
        NodeKind::ChromaticAberration { amount } => {
            row(ui, CompositeText::EffectAmount, |ui| {
                ui.add(Slider::new(amount, -0.05..=0.05));
            });
        }
        NodeKind::Grain { amount, size, seed } => {
            row(ui, CompositeText::EffectAmount, |ui| {
                ui.add(Slider::new(amount, 0.0..=1.0));
            });
            row(ui, CompositeText::Size, |ui| {
                ui.add(Slider::new(size, 1.0..=8.0));
            });
            row(ui, CompositeText::Seed, |ui| {
                ui.add(DragValue::new(seed));
            });
        }
        NodeKind::Sharpen { amount, radius } => {
            row(ui, CompositeText::EffectAmount, |ui| {
                ui.add(Slider::new(amount, 0.0..=4.0));
            });
            row(ui, CompositeText::Radius, |ui| {
                ui.add(Slider::new(radius, 0.1..=MAX_SHARPEN_RADIUS));
            });
        }
        _ => {}
    }
}
