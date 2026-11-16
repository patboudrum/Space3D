//! The controls of a glare node.

use egui::{ComboBox, Slider, Ui};
use space3d_compositor::{GlareMode, MAX_GLARE_DIRECTIONS, NodeId, NodeKind};

use crate::strings::{self, CompositeText};

const ROW: f32 = 30.0;

/// Height of the controls: the streak settings only show for streaks.
pub(super) fn body_height(mode: GlareMode) -> f32 {
    match mode {
        GlareMode::Bloom => 5.0 * ROW,
        GlareMode::Streaks => 7.0 * ROW,
    }
}

pub(super) fn row(ui: &mut Ui, text: CompositeText, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.label(strings::composite(text));
        add(ui);
    });
}

/// The controls of `kind`, which must be a glare.
pub(super) fn edit(ui: &mut Ui, id: NodeId, kind: &mut NodeKind) {
    let NodeKind::Glare {
        mode,
        threshold,
        intensity,
        size,
        angle,
        directions,
        tint,
    } = kind
    else {
        return;
    };
    row(ui, CompositeText::Mode, |ui| {
        ComboBox::from_id_salt(("composite-glare-mode", id.0))
            .selected_text(strings::glare_mode(*mode))
            .show_ui(ui, |ui| {
                for m in GlareMode::ALL {
                    ui.selectable_value(mode, m, strings::glare_mode(m));
                }
            });
    });
    row(ui, CompositeText::Threshold, |ui| {
        ui.add(Slider::new(threshold, 0.0..=8.0));
    });
    row(ui, CompositeText::Intensity, |ui| {
        ui.add(Slider::new(intensity, 0.0..=8.0));
    });
    row(ui, CompositeText::Size, |ui| {
        ui.add(Slider::new(size, 0.01..=1.0).logarithmic(true));
    });
    if *mode == GlareMode::Streaks {
        row(ui, CompositeText::Angle, |ui| {
            ui.add(Slider::new(angle, -180.0..=180.0));
        });
        row(ui, CompositeText::Directions, |ui| {
            ui.add(Slider::new(directions, 1..=MAX_GLARE_DIRECTIONS));
        });
    }
    row(ui, CompositeText::Tint, |ui| tint_button(ui, tint));
}

/// A colour button for a linear colour: the button works in display colours.
pub(super) fn tint_button(ui: &mut Ui, tint: &mut [f32; 3]) {
    let mut shown = tint.map(|v| v.max(0.0).powf(1.0 / 2.2));
    if ui.color_edit_button_rgb(&mut shown).changed() {
        *tint = shown.map(|v| v.powf(2.2));
    }
}
