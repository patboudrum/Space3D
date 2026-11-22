//! The "Fog" section of the Properties panel: a height fog (colour, visibility, height, base,
//! glow towards the light, veil over the sky, light shafts, patchy density).
//!
//! Same editing model as the lens: a value being edited is kept in a draft and shown live
//! ([`EditRequest::PreviewFog`]) while the mouse button or a text field is held; when it is
//! released the whole change is sent as one [`EditRequest::SetFog`], one undo step. The checkbox
//! and reset are discrete: one click, one step.

use egui::emath::Numeric;
use egui::{Button, Checkbox, DragValue, RichText, Ui};
use space3d_core::{
    FOG_BASE_RANGE, FOG_HEIGHT_RANGE, FogParams, MAX_FOG_GLOW, MAX_NOISE_OCTAVES, MAX_NOISE_SCALE,
    Scene, VISIBILITY_RANGE,
};

use super::materials::color_picker;
use super::{Outcome, PropertiesPanel};
use crate::outliner::EditRequest;
use crate::strings::{self, FogText};
use crate::theme;

/// A number field with a label, a hover hint and a log-like drag speed (a whole number when
/// `decimals` is 0).
fn field<N: Numeric>(
    ui: &mut Ui,
    (label, hint): (FogText, FogText),
    (value, range, decimals): (&mut N, std::ops::RangeInclusive<N>, usize),
    name: &str,
    out: &mut Outcome,
) {
    ui.horizontal(|ui| {
        ui.label(strings::fog(label))
            .on_hover_text(strings::fog(hint));
        let floor = if decimals == 0 { 0.05 } else { 0.01 };
        let speed = (value.to_f64().abs() * 0.02).max(floor);
        let drag = ui.add(
            DragValue::new(value)
                .speed(speed)
                .fixed_decimals(decimals)
                .range(range),
        );
        out.field(format!("fog-{name}"), &drag);
    });
}

impl PropertiesPanel {
    pub(super) fn fog(&mut self, ui: &mut Ui, scene: &Scene, requests: &mut Vec<EditRequest>) {
        let stored = *scene.fog();
        let mut f = self.fog_draft.unwrap_or(stored);
        let mut out = Outcome::default();
        let mut commit = false;

        ui.label(RichText::new(strings::fog(FogText::Title)).strong());
        ui.label(
            RichText::new(strings::fog(FogText::Hint))
                .small()
                .color(theme::text_dim()),
        );
        ui.add_space(4.0);
        let enabled = ui
            .add(Checkbox::new(
                &mut f.enabled,
                strings::fog(FogText::Enabled),
            ))
            .on_hover_text(strings::fog(FogText::EnabledHint));
        self.mark("fog-enabled", &enabled);
        commit |= enabled.changed();
        if f.enabled {
            ui.horizontal(|ui| {
                ui.label(strings::fog(FogText::Color));
                let (changed, response) = color_picker(ui, &mut f.color);
                self.mark("fog-color", &response);
                out.edited |= changed;
                out.released |= response.lost_focus();
            });
            field(
                ui,
                (FogText::Visibility, FogText::VisibilityHint),
                (
                    &mut f.visibility,
                    VISIBILITY_RANGE.0..=VISIBILITY_RANGE.1,
                    1,
                ),
                "visibility",
                &mut out,
            );
            field(
                ui,
                (FogText::Height, FogText::HeightHint),
                (&mut f.height, FOG_HEIGHT_RANGE.0..=FOG_HEIGHT_RANGE.1, 1),
                "height",
                &mut out,
            );
            field(
                ui,
                (FogText::Base, FogText::BaseHint),
                (&mut f.base, FOG_BASE_RANGE.0..=FOG_BASE_RANGE.1, 1),
                "base",
                &mut out,
            );
            field(
                ui,
                (FogText::Glow, FogText::GlowHint),
                (&mut f.glow, 0.0..=MAX_FOG_GLOW, 2),
                "glow",
                &mut out,
            );
            field(
                ui,
                (FogText::Sky, FogText::SkyHint),
                (&mut f.sky, 0.0..=1.0, 2),
                "sky",
                &mut out,
            );
            field(
                ui,
                (FogText::Rays, FogText::RaysHint),
                (&mut f.rays, 0.0..=1.0, 2),
                "rays",
                &mut out,
            );
            field(
                ui,
                (FogText::Noise, FogText::NoiseHint),
                (&mut f.noise.amount, 0.0..=1.0, 2),
                "noise",
                &mut out,
            );
            if f.noise.amount > 0.0 {
                field(
                    ui,
                    (FogText::NoiseScale, FogText::NoiseScaleHint),
                    (&mut f.noise.scale, 0.1..=MAX_NOISE_SCALE, 1),
                    "noise-scale",
                    &mut out,
                );
                field(
                    ui,
                    (FogText::NoiseOctaves, FogText::NoiseOctavesHint),
                    (&mut f.noise.octaves, 1..=MAX_NOISE_OCTAVES, 0),
                    "noise-octaves",
                    &mut out,
                );
                field(
                    ui,
                    (FogText::NoiseSeed, FogText::NoiseSeedHint),
                    (&mut f.noise.seed, 0..=u32::MAX, 0),
                    "noise-seed",
                    &mut out,
                );
            }
        }
        let reset = ui.add(Button::new(strings::fog(FogText::Reset)));
        self.mark("fog-reset", &reset);
        if reset.clicked() {
            f = FogParams::default();
            commit = true;
        }

        #[cfg(test)]
        self.marks.append(&mut out.marks);
        let pending = self.fog_draft.is_some();
        if commit {
            self.fog_draft = None;
            if f != stored {
                requests.push(EditRequest::SetFog(f));
            }
        } else if out.edited || pending {
            // Held mouse button or focused text field: the edit goes on, show it live.
            let busy = ui.input(|i| i.pointer.any_down()) || ui.ctx().egui_wants_keyboard_input();
            if busy {
                self.fog_draft = Some(f);
                requests.push(EditRequest::PreviewFog(f));
            } else {
                self.fog_draft = None;
                if f != stored {
                    requests.push(EditRequest::SetFog(f));
                }
            }
        }
    }
}
