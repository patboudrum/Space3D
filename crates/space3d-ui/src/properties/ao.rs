//! The "Ambient occlusion" section of the Properties panel: the darkening of creases and contacts
//! (radius, intensity, quality).
//!
//! Same editing model as the shadows: a value being edited is kept in a draft and shown live
//! ([`EditRequest::PreviewAo`]) while the mouse button or a text field is held; when it is
//! released the whole change is sent as one [`EditRequest::SetAo`], one undo step. The checkbox,
//! the list and reset are discrete: one click, one step.

use egui::{Button, Checkbox, ComboBox, DragValue, RichText, Ui};
use space3d_core::{AO_QUALITIES, AoParams, MAX_AO_INTENSITY, MAX_AO_RADIUS, Scene};

use super::{Outcome, PropertiesPanel};
use crate::outliner::EditRequest;
use crate::strings::{self, AoText};
use crate::theme;

/// A number field with a label and a hover hint.
fn field(
    ui: &mut Ui,
    (label, hint): (AoText, AoText),
    (value, range, decimals): (&mut f32, std::ops::RangeInclusive<f32>, usize),
    name: &str,
    out: &mut Outcome,
) {
    ui.horizontal(|ui| {
        ui.label(strings::ao(label))
            .on_hover_text(strings::ao(hint));
        let speed = if *range.end() > 10.0 {
            (value.abs() * 0.02).max(0.01)
        } else {
            0.01
        };
        let drag = ui.add(
            DragValue::new(value)
                .speed(speed)
                .fixed_decimals(decimals)
                .range(range),
        );
        out.field(format!("ao-{name}"), &drag);
    });
}

impl PropertiesPanel {
    pub(super) fn ao(&mut self, ui: &mut Ui, scene: &Scene, requests: &mut Vec<EditRequest>) {
        let stored = *scene.ao();
        let mut a = self.ao_draft.unwrap_or(stored);
        let mut out = Outcome::default();
        let mut commit = false;

        ui.label(RichText::new(strings::ao(AoText::Title)).strong());
        ui.label(
            RichText::new(strings::ao(AoText::Hint))
                .small()
                .color(theme::text_dim()),
        );
        ui.add_space(4.0);
        let enabled = ui
            .add(Checkbox::new(&mut a.enabled, strings::ao(AoText::Enabled)))
            .on_hover_text(strings::ao(AoText::EnabledHint));
        self.mark("ao-enabled", &enabled);
        commit |= enabled.changed();
        if a.enabled {
            field(
                ui,
                (AoText::Radius, AoText::RadiusHint),
                (&mut a.radius, 0.0..=MAX_AO_RADIUS, 2),
                "radius",
                &mut out,
            );
            field(
                ui,
                (AoText::Intensity, AoText::IntensityHint),
                (&mut a.intensity, 0.0..=MAX_AO_INTENSITY, 2),
                "intensity",
                &mut out,
            );
            ui.horizontal(|ui| {
                ui.label(strings::ao(AoText::Quality))
                    .on_hover_text(strings::ao(AoText::QualityHint));
                let shown = ComboBox::from_id_salt("ao-quality")
                    .selected_text(a.quality.to_string())
                    .show_ui(ui, |ui| {
                        for quality in AO_QUALITIES {
                            let picked =
                                ui.selectable_label(a.quality == quality, quality.to_string());
                            if picked.clicked() && a.quality != quality {
                                a.quality = quality;
                                commit = true;
                            }
                        }
                    });
                self.mark("ao-quality", &shown.response);
            });
        }
        let reset = ui.add(Button::new(strings::ao(AoText::Reset)));
        self.mark("ao-reset", &reset);
        if reset.clicked() {
            a = AoParams::default();
            commit = true;
        }

        #[cfg(test)]
        self.marks.append(&mut out.marks);
        let pending = self.ao_draft.is_some();
        if commit {
            self.ao_draft = None;
            if a != stored {
                requests.push(EditRequest::SetAo(a));
            }
        } else if out.edited || pending {
            // Held mouse button or focused text field: the edit goes on, show it live.
            let busy = ui.input(|i| i.pointer.any_down()) || ui.ctx().egui_wants_keyboard_input();
            if busy {
                self.ao_draft = Some(a);
                requests.push(EditRequest::PreviewAo(a));
            } else {
                self.ao_draft = None;
                if a != stored {
                    requests.push(EditRequest::SetAo(a));
                }
            }
        }
    }
}
