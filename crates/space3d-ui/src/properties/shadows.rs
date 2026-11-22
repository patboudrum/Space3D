//! The "Shadows" section of the Properties panel: cascaded shadows of the world's key light
//! (resolution, cascades, range, strength, softness, bias).
//!
//! Same editing model as the fog: a value being edited is kept in a draft and shown live
//! ([`EditRequest::PreviewShadows`]) while the mouse button or a text field is held; when it is
//! released the whole change is sent as one [`EditRequest::SetShadows`], one undo step. The
//! checkbox, the lists and reset are discrete: one click, one step.

use egui::{Button, Checkbox, ComboBox, DragValue, RichText, Ui};
use space3d_core::{
    MAX_CASCADES, MAX_SHADOW_BIAS, MAX_SHADOW_DISTANCE, SHADOW_RESOLUTIONS, Scene, ShadowParams,
};

use super::{Outcome, PropertiesPanel};
use crate::outliner::EditRequest;
use crate::strings::{self, ShadowText};
use crate::theme;

/// A number field with a label and a hover hint.
fn field(
    ui: &mut Ui,
    (label, hint): (ShadowText, ShadowText),
    (value, range, decimals): (&mut f32, std::ops::RangeInclusive<f32>, usize),
    name: &str,
    out: &mut Outcome,
) {
    ui.horizontal(|ui| {
        ui.label(strings::shadows(label))
            .on_hover_text(strings::shadows(hint));
        let speed = if *range.end() > 10.0 {
            (value.abs() * 0.02).max(0.05)
        } else {
            0.01
        };
        let drag = ui.add(
            DragValue::new(value)
                .speed(speed)
                .fixed_decimals(decimals)
                .range(range),
        );
        out.field(format!("shadow-{name}"), &drag);
    });
}

impl PropertiesPanel {
    pub(super) fn shadows(&mut self, ui: &mut Ui, scene: &Scene, requests: &mut Vec<EditRequest>) {
        let stored = *scene.shadows();
        let mut s = self.shadow_draft.unwrap_or(stored);
        let mut out = Outcome::default();
        let mut commit = false;

        ui.label(RichText::new(strings::shadows(ShadowText::Title)).strong());
        ui.label(
            RichText::new(strings::shadows(ShadowText::Hint))
                .small()
                .color(theme::text_dim()),
        );
        ui.add_space(4.0);
        let enabled = ui
            .add(Checkbox::new(
                &mut s.enabled,
                strings::shadows(ShadowText::Enabled),
            ))
            .on_hover_text(strings::shadows(ShadowText::EnabledHint));
        self.mark("shadow-enabled", &enabled);
        commit |= enabled.changed();
        if s.enabled {
            ui.horizontal(|ui| {
                ui.label(strings::shadows(ShadowText::Resolution))
                    .on_hover_text(strings::shadows(ShadowText::ResolutionHint));
                let shown = ComboBox::from_id_salt("shadow-resolution")
                    .selected_text(s.resolution.to_string())
                    .show_ui(ui, |ui| {
                        for size in SHADOW_RESOLUTIONS {
                            let picked =
                                ui.selectable_label(s.resolution == size, size.to_string());
                            if picked.clicked() && s.resolution != size {
                                s.resolution = size;
                                commit = true;
                            }
                        }
                    });
                self.mark("shadow-resolution", &shown.response);
            });
            ui.horizontal(|ui| {
                ui.label(strings::shadows(ShadowText::Cascades))
                    .on_hover_text(strings::shadows(ShadowText::CascadesHint));
                let shown = ComboBox::from_id_salt("shadow-cascades")
                    .selected_text(s.cascades.to_string())
                    .show_ui(ui, |ui| {
                        for count in 1..=MAX_CASCADES as u32 {
                            let picked =
                                ui.selectable_label(s.cascades == count, count.to_string());
                            if picked.clicked() && s.cascades != count {
                                s.cascades = count;
                                commit = true;
                            }
                        }
                    });
                self.mark("shadow-cascades", &shown.response);
            });
            field(
                ui,
                (ShadowText::Distance, ShadowText::DistanceHint),
                (&mut s.distance, 0.0..=MAX_SHADOW_DISTANCE, 1),
                "distance",
                &mut out,
            );
            field(
                ui,
                (ShadowText::Strength, ShadowText::StrengthHint),
                (&mut s.strength, 0.0..=1.0, 2),
                "strength",
                &mut out,
            );
            field(
                ui,
                (ShadowText::Softness, ShadowText::SoftnessHint),
                (&mut s.softness, 0.0..=1.0, 2),
                "softness",
                &mut out,
            );
            field(
                ui,
                (ShadowText::Bias, ShadowText::BiasHint),
                (&mut s.bias, 0.0..=MAX_SHADOW_BIAS, 2),
                "bias",
                &mut out,
            );
        }
        let reset = ui.add(Button::new(strings::shadows(ShadowText::Reset)));
        self.mark("shadow-reset", &reset);
        if reset.clicked() {
            s = ShadowParams::default();
            commit = true;
        }

        #[cfg(test)]
        self.marks.append(&mut out.marks);
        let pending = self.shadow_draft.is_some();
        if commit {
            self.shadow_draft = None;
            if s != stored {
                requests.push(EditRequest::SetShadows(s));
            }
        } else if out.edited || pending {
            // Held mouse button or focused text field: the edit goes on, show it live.
            let busy = ui.input(|i| i.pointer.any_down()) || ui.ctx().egui_wants_keyboard_input();
            if busy {
                self.shadow_draft = Some(s);
                requests.push(EditRequest::PreviewShadows(s));
            } else {
                self.shadow_draft = None;
                if s != stored {
                    requests.push(EditRequest::SetShadows(s));
                }
            }
        }
    }
}
