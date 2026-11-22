//! The "World" section of the Properties panel: the starfield and nebula around the scene.
//!
//! Like the material editor, a number or colour being edited is kept in a draft and shown live
//! (`EditRequest::PreviewWorld`) while the mouse button or a text field is held; when it is
//! released the whole change is sent as one [`EditRequest::SetWorld`], one undo step. Re-roll
//! and reset are discrete: one click, one step.

use std::ops::RangeInclusive;

use egui::{Button, DragValue, RichText, Ui};
use space3d_core::{Scene, WorldParams};

use super::materials::color_picker;
use super::{Outcome, PropertiesPanel};
use crate::outliner::EditRequest;
use crate::strings::{self, WorldText};
use crate::theme;

/// A 0..max number field of the world.
struct Field {
    label: WorldText,
    name: &'static str,
    range: RangeInclusive<f32>,
    hint: Option<WorldText>,
}

impl PropertiesPanel {
    pub(super) fn world(&mut self, ui: &mut Ui, scene: &Scene, requests: &mut Vec<EditRequest>) {
        let stored = *scene.world();
        let mut w = self.world_draft.unwrap_or(stored);
        let mut out = Outcome::default();
        let mut commit = false;

        ui.label(RichText::new(strings::world(WorldText::Title)).strong());
        ui.label(
            RichText::new(strings::world(WorldText::Hint))
                .small()
                .color(theme::text_dim()),
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(strings::world(WorldText::Seed))
                .on_hover_text(strings::world(WorldText::SeedHint));
            let seed = ui.add(DragValue::new(&mut w.seed).speed(1.0));
            out.field("world-seed".into(), &seed);
            let reroll = ui
                .add(Button::new(strings::world(WorldText::Reroll)))
                .on_hover_text(strings::world(WorldText::RerollHint));
            self.mark("world-reroll", &reroll);
            if reroll.clicked() {
                w = w.reroll();
                commit = true;
            }
        });
        let fields = [
            (WorldText::StarDensity, "star-density", 0.0..=1.0, None),
            (
                WorldText::StarBrightness,
                "star-brightness",
                0.0..=4.0,
                None,
            ),
            (WorldText::NebulaAmount, "nebula-amount", 0.0..=1.0, None),
            (WorldText::NebulaScale, "nebula-scale", 0.5..=6.0, None),
            (WorldText::NebulaGlow, "nebula-glow", 0.0..=2.0, None),
            (
                WorldText::Light,
                "light",
                0.0..=2.0,
                Some(WorldText::LightHint),
            ),
        ];
        for (label, name, range, hint) in fields {
            let field = Field {
                label,
                name,
                range,
                hint,
            };
            let value = match name {
                "star-density" => &mut w.star_density,
                "star-brightness" => &mut w.star_brightness,
                "nebula-amount" => &mut w.nebula_amount,
                "nebula-scale" => &mut w.nebula_scale,
                "nebula-glow" => &mut w.nebula_glow,
                _ => &mut w.light_intensity,
            };
            self.number(ui, &field, value, &mut out);
        }
        ui.horizontal(|ui| {
            ui.label(strings::world(WorldText::Palette))
                .on_hover_text(strings::world(WorldText::PaletteHint));
            for (i, colour) in w.palette.iter_mut().enumerate() {
                let (changed, response) = color_picker(ui, colour);
                self.mark(&format!("world-colour-{i}"), &response);
                out.edited |= changed;
            }
        });
        let reset = ui
            .add(Button::new(strings::world(WorldText::Reset)))
            .on_hover_text(strings::world(WorldText::ResetHint));
        self.mark("world-reset", &reset);
        if reset.clicked() {
            w = WorldParams::default();
            commit = true;
        }

        #[cfg(test)]
        self.marks.append(&mut out.marks);
        let pending = self.world_draft.is_some();
        if commit {
            self.world_draft = None;
            if w != stored {
                requests.push(EditRequest::SetWorld(w));
            }
        } else if out.edited || pending {
            // Held mouse button or focused text field: the edit goes on, show it live.
            let busy = ui.input(|i| i.pointer.any_down()) || ui.ctx().egui_wants_keyboard_input();
            if busy {
                self.world_draft = Some(w);
                requests.push(EditRequest::PreviewWorld(w));
            } else {
                self.world_draft = None;
                if w != stored {
                    requests.push(EditRequest::SetWorld(w));
                }
            }
        }
    }

    fn number(&mut self, ui: &mut Ui, field: &Field, value: &mut f32, out: &mut Outcome) {
        ui.horizontal(|ui| {
            let label = ui.label(strings::world(field.label));
            if let Some(hint) = field.hint {
                label.on_hover_text(strings::world(hint));
            }
            let (lo, hi) = (*field.range.start(), *field.range.end());
            let drag = ui.add(
                DragValue::new(value)
                    .speed((hi - lo) / 200.0)
                    .fixed_decimals(2)
                    .range(field.range.clone()),
            );
            out.field(format!("world-{}", field.name), &drag);
        });
    }
}
