//! The "Planet" section of the Properties panel: the look of a procedural planet.
//!
//! Same editing model as the world: a number or colour being edited is kept in a draft and shown
//! live ([`EditRequest::PreviewPlanet`]) while the mouse button or a text field is held; when it
//! is released the whole change is sent as one [`EditRequest::SetPlanet`], one undo step.
//! Re-roll and the type choice are discrete: one click, one step.

use std::ops::RangeInclusive;

use egui::{Button, ComboBox, DragValue, RichText, Ui};
use space3d_core::{Node, PlanetKind, PlanetParams};

use super::materials::color_picker;
use super::{Outcome, PropertiesPanel};
use crate::outliner::EditRequest;
use crate::strings::{self, PlanetText};
use crate::theme;

impl PropertiesPanel {
    /// Shows the section of a planet node; `false` (nothing shown) for any other node.
    pub(super) fn planet(
        &mut self,
        ui: &mut Ui,
        node: &Node,
        requests: &mut Vec<EditRequest>,
    ) -> bool {
        let Some(stored) = node.planet else {
            self.planet_draft = None;
            return false;
        };
        let mut p = match self.planet_draft {
            Some((id, draft)) if id == node.id => draft,
            _ => stored,
        };
        let kind = p.kind;
        let mut out = Outcome::default();
        let mut commit = false;

        ui.label(RichText::new(strings::planet(PlanetText::Title)).strong());
        ui.label(
            RichText::new(strings::planet(PlanetText::Hint))
                .small()
                .color(theme::text_dim()),
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(strings::planet(PlanetText::Kind))
                .on_hover_text(strings::planet(PlanetText::KindHint));
            let combo = ComboBox::from_id_salt("planet-kind")
                .selected_text(strings::planet_kind_name(kind))
                .show_ui(ui, |ui| {
                    for other in PlanetKind::ALL {
                        let item =
                            ui.selectable_label(kind == other, strings::planet_kind_name(other));
                        self.mark(&format!("planet-kind-{}", other.id()), &item);
                        if item.clicked() && other != kind {
                            p = PlanetParams::new(other, p.seed);
                            commit = true;
                        }
                    }
                });
            self.mark("planet-kind", &combo.response);
        });
        ui.horizontal(|ui| {
            ui.label(strings::planet(PlanetText::Seed))
                .on_hover_text(strings::planet(PlanetText::SeedHint));
            let seed = ui.add(DragValue::new(&mut p.seed).speed(1.0));
            out.field("planet-seed".into(), &seed);
            let reroll = ui
                .add(Button::new(strings::planet(PlanetText::Reroll)))
                .on_hover_text(strings::planet(PlanetText::RerollHint));
            self.mark("planet-reroll", &reroll);
            if reroll.clicked() {
                p = p.reroll();
                commit = true;
            }
        });
        let hint = Some(PlanetText::ScaleHint);
        number(
            ui,
            (strings::planet(PlanetText::Scale), hint),
            0.5..=6.0,
            &mut p.scale,
            "scale",
            &mut out,
        );
        number(
            ui,
            (strings::planet_relief(kind), None),
            0.0..=1.0,
            &mut p.relief,
            "relief",
            &mut out,
        );
        number(
            ui,
            (strings::planet_coverage(kind), None),
            0.0..=1.0,
            &mut p.coverage,
            "coverage",
            &mut out,
        );
        if kind == PlanetKind::Terrestrial {
            let hint = Some(PlanetText::CapsHint);
            number(
                ui,
                (strings::planet(PlanetText::Caps), hint),
                0.0..=1.0,
                &mut p.caps,
                "caps",
                &mut out,
            );
        }
        ui.horizontal(|ui| {
            ui.label(strings::planet(PlanetText::Palette))
                .on_hover_text(strings::planet_palette_hint(kind));
            for (i, colour) in p.palette.iter_mut().enumerate() {
                let (changed, response) = color_picker(ui, colour);
                self.mark(&format!("planet-colour-{i}"), &response);
                out.edited |= changed;
            }
        });

        let hint = Some(PlanetText::AtmosphereHint);
        number(
            ui,
            (strings::planet(PlanetText::Atmosphere), hint),
            0.0..=1.0,
            &mut p.atmosphere,
            "atmosphere",
            &mut out,
        );
        ui.horizontal(|ui| {
            ui.label(strings::planet(PlanetText::AtmosphereColour));
            let (changed, response) = color_picker(ui, &mut p.atmosphere_color);
            self.mark("planet-atmosphere-colour", &response);
            out.edited |= changed;
        });
        if kind.has_clouds() {
            let hint = Some(PlanetText::CloudsHint);
            number(
                ui,
                (strings::planet(PlanetText::Clouds), hint),
                0.0..=1.0,
                &mut p.clouds,
                "clouds",
                &mut out,
            );
        }
        if kind == PlanetKind::Terrestrial {
            let hint = Some(PlanetText::CityLightsHint);
            number(
                ui,
                (strings::planet(PlanetText::CityLights), hint),
                0.0..=1.0,
                &mut p.city_lights,
                "city-lights",
                &mut out,
            );
        }

        let hint = Some(PlanetText::RingHint);
        number(
            ui,
            (strings::planet(PlanetText::Ring), hint),
            0.0..=1.0,
            &mut p.ring,
            "ring",
            &mut out,
        );
        if p.ring > 0.0 {
            let hint = Some(PlanetText::RingRadiusHint);
            number(
                ui,
                (strings::planet(PlanetText::RingInner), hint),
                1.1..=3.0,
                &mut p.ring_inner,
                "ring-inner",
                &mut out,
            );
            number(
                ui,
                (strings::planet(PlanetText::RingOuter), hint),
                1.2..=5.0,
                &mut p.ring_outer,
                "ring-outer",
                &mut out,
            );
            // The ring keeps some width whichever edge was dragged last.
            p.ring_outer = p.ring_outer.max(p.ring_inner + 0.1);
            ui.horizontal(|ui| {
                ui.label(strings::planet(PlanetText::RingColour));
                let (changed, response) = color_picker(ui, &mut p.ring_color);
                self.mark("planet-ring-colour", &response);
                out.edited |= changed;
            });
        }

        #[cfg(test)]
        self.marks.append(&mut out.marks);
        let pending = self.planet_draft.is_some();
        if commit {
            self.planet_draft = None;
            if p != stored {
                requests.push(EditRequest::SetPlanet(node.id, p));
            }
        } else if out.edited || pending {
            // Held mouse button or focused text field: the edit goes on, show it live.
            let busy = ui.input(|i| i.pointer.any_down()) || ui.ctx().egui_wants_keyboard_input();
            if busy {
                self.planet_draft = Some((node.id, p));
                requests.push(EditRequest::PreviewPlanet(node.id, p));
            } else {
                self.planet_draft = None;
                if p != stored {
                    requests.push(EditRequest::SetPlanet(node.id, p));
                }
            }
        }
        true
    }
}

/// A numeric field with its label (and an optional hover text).
fn number(
    ui: &mut Ui,
    (label, hint): (String, Option<PlanetText>),
    range: RangeInclusive<f32>,
    value: &mut f32,
    name: &str,
    out: &mut Outcome,
) {
    ui.horizontal(|ui| {
        let label = ui.label(label);
        if let Some(hint) = hint {
            label.on_hover_text(strings::planet(hint));
        }
        let (lo, hi) = (*range.start(), *range.end());
        let drag = ui.add(
            DragValue::new(value)
                .speed((hi - lo) / 200.0)
                .fixed_decimals(2)
                .range(range),
        );
        out.field(format!("planet-{name}"), &drag);
    });
}
