//! The controls of the depth nodes: depth of field and depth fog.

use egui::{RichText, Slider, Ui};
use space3d_compositor::{MAX_DOF_RADIUS, NodeKind};

use super::glare::{row, tint_button};
use crate::strings::{self, CompositeText};
use crate::theme;

const ROW: f32 = 30.0;

/// Height of the controls (one row per setting, then the line that names the 2nd input).
pub(super) fn body_height(kind: &NodeKind) -> f32 {
    match kind {
        NodeKind::DepthFog { .. } => 5.0 * ROW,
        _ => 3.0 * ROW,
    }
}

/// The controls of `kind`, which must be a depth node.
pub(super) fn edit(ui: &mut Ui, kind: &mut NodeKind) {
    match kind {
        NodeKind::DepthOfField { focus, aperture } => {
            row(ui, CompositeText::FocusDistance, |ui| {
                ui.add(Slider::new(focus, 0.01..=100_000.0).logarithmic(true));
            });
            row(ui, CompositeText::Aperture, |ui| {
                ui.add(Slider::new(aperture, 0.0..=MAX_DOF_RADIUS));
            });
        }
        NodeKind::DepthFog {
            color,
            density,
            start,
            sky,
        } => {
            row(ui, CompositeText::Color, |ui| tint_button(ui, color));
            row(ui, CompositeText::Density, |ui| {
                ui.add(Slider::new(density, 0.0001..=10.0).logarithmic(true));
            });
            row(ui, CompositeText::FogStart, |ui| {
                ui.add(Slider::new(start, 0.0..=100_000.0).logarithmic(true));
            });
            row(ui, CompositeText::FogSky, |ui| {
                ui.add(Slider::new(sky, 0.0..=1.0));
            });
        }
        _ => return,
    }
    ui.label(
        RichText::new(strings::composite(CompositeText::DepthHint))
            .small()
            .color(theme::text_dim()),
    )
    .on_hover_text(strings::composite(CompositeText::DepthHintLong));
}
