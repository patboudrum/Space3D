//! The "Star" section of the Properties panel: the look of a star and its lens flare.
//!
//! Same editing model as the planet: a value being edited is kept in a draft and shown live
//! ([`EditRequest::PreviewStar`]) while the mouse button or a text field is held; when it is
//! released the whole change is sent as one [`EditRequest::SetStar`], one undo step.

use std::ops::RangeInclusive;

use egui::{Button, Color32, DragValue, RichText, Sense, Ui, vec2};
use space3d_core::Node;

use super::{Outcome, PropertiesPanel};
use crate::outliner::EditRequest;
use crate::strings::{self, StarText};
use crate::theme;

impl PropertiesPanel {
    /// Shows the section of a star node; `false` (nothing shown) for any other node.
    pub(super) fn star(
        &mut self,
        ui: &mut Ui,
        node: &Node,
        requests: &mut Vec<EditRequest>,
    ) -> bool {
        let Some(stored) = node.star else {
            self.star_draft = None;
            return false;
        };
        let mut s = match self.star_draft {
            Some((id, draft)) if id == node.id => draft,
            _ => stored,
        };
        let mut out = Outcome::default();
        let mut commit = false;

        ui.label(RichText::new(strings::star(StarText::Title)).strong());
        ui.label(
            RichText::new(strings::star(StarText::Hint))
                .small()
                .color(theme::text_dim()),
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(strings::star(StarText::Seed))
                .on_hover_text(strings::star(StarText::SeedHint));
            let seed = ui.add(DragValue::new(&mut s.seed).speed(1.0));
            out.field("star-seed".into(), &seed);
            let reroll = ui
                .add(Button::new(strings::star(StarText::Reroll)))
                .on_hover_text(strings::star(StarText::RerollHint));
            self.mark("star-reroll", &reroll);
            if reroll.clicked() {
                s = s.reroll();
                commit = true;
            }
        });
        ui.horizontal(|ui| {
            ui.label(strings::star(StarText::Temperature))
                .on_hover_text(strings::star(StarText::TemperatureHint));
            let (lo, hi) = space3d_core::TEMPERATURE_RANGE;
            let drag = ui.add(
                DragValue::new(&mut s.temperature)
                    .speed(25.0)
                    .range(lo..=hi)
                    .fixed_decimals(0)
                    .suffix(" K"),
            );
            out.field("star-temperature".into(), &drag);
            // The colour of the light, as it will look.
            let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
            let [r, g, b] = s.color();
            ui.painter()
                .rect_filled(rect, 3.0, Color32::from(egui::Rgba::from_rgb(r, g, b)));
        });
        let fields: [(StarText, StarText, RangeInclusive<f32>, &str); 3] = [
            (
                StarText::Intensity,
                StarText::IntensityHint,
                0.2..=8.0,
                "intensity",
            ),
            (
                StarText::Granulation,
                StarText::GranulationHint,
                0.0..=1.0,
                "granulation",
            ),
            (StarText::Corona, StarText::CoronaHint, 0.0..=1.0, "corona"),
        ];
        let values = [&mut s.intensity, &mut s.granulation, &mut s.corona];
        for ((label, hint, range, name), value) in fields.into_iter().zip(values) {
            number(ui, (label, hint), range, value, name, &mut out);
        }

        ui.add_space(6.0);
        ui.label(RichText::new(strings::star(StarText::FlareTitle)).strong());
        number(
            ui,
            (StarText::Flare, StarText::FlareHint),
            0.0..=1.0,
            &mut s.flare,
            "flare",
            &mut out,
        );
        if s.flare > 0.0 {
            whole(
                ui,
                (StarText::Ghosts, StarText::GhostsHint),
                0..=8,
                &mut s.ghosts,
                "ghosts",
                &mut out,
            );
            whole(
                ui,
                (StarText::Streaks, StarText::StreaksHint),
                0..=4,
                &mut s.streaks,
                "streaks",
                &mut out,
            );
            if s.streaks > 0 {
                let hint = StarText::StreaksHint;
                number(
                    ui,
                    (StarText::StreakLength, hint),
                    0.0..=1.0,
                    &mut s.streak_length,
                    "streak-length",
                    &mut out,
                );
            }
            number(
                ui,
                (StarText::Halo, StarText::HaloHint),
                0.0..=1.0,
                &mut s.halo,
                "halo",
                &mut out,
            );
            let hint = StarText::DispersionHint;
            number(
                ui,
                (StarText::Dispersion, hint),
                0.0..=1.0,
                &mut s.dispersion,
                "dispersion",
                &mut out,
            );
        }

        #[cfg(test)]
        self.marks.append(&mut out.marks);
        let pending = self.star_draft.is_some();
        if commit {
            self.star_draft = None;
            if s != stored {
                requests.push(EditRequest::SetStar(node.id, s));
            }
        } else if out.edited || pending {
            // Held mouse button or focused text field: the edit goes on, show it live.
            let busy = ui.input(|i| i.pointer.any_down()) || ui.ctx().egui_wants_keyboard_input();
            if busy {
                self.star_draft = Some((node.id, s));
                requests.push(EditRequest::PreviewStar(node.id, s));
            } else {
                self.star_draft = None;
                if s != stored {
                    requests.push(EditRequest::SetStar(node.id, s));
                }
            }
        }
        true
    }
}

/// A numeric field with its label and hover text.
fn number(
    ui: &mut Ui,
    (label, hint): (StarText, StarText),
    range: RangeInclusive<f32>,
    value: &mut f32,
    name: &str,
    out: &mut Outcome,
) {
    ui.horizontal(|ui| {
        ui.label(strings::star(label))
            .on_hover_text(strings::star(hint));
        let (lo, hi) = (*range.start(), *range.end());
        let drag = ui.add(
            DragValue::new(value)
                .speed((hi - lo) / 200.0)
                .fixed_decimals(2)
                .range(range),
        );
        out.field(format!("star-{name}"), &drag);
    });
}

/// A whole-number field with its label and hover text.
fn whole(
    ui: &mut Ui,
    (label, hint): (StarText, StarText),
    range: RangeInclusive<u32>,
    value: &mut u32,
    name: &str,
    out: &mut Outcome,
) {
    ui.horizontal(|ui| {
        ui.label(strings::star(label))
            .on_hover_text(strings::star(hint));
        let drag = ui.add(DragValue::new(value).speed(0.1).range(range));
        out.field(format!("star-{name}"), &drag);
    });
}
