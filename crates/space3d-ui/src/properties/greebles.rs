//! The "Greebles" section of the Properties panel: scatter kitbash parts on the selected faces
//! or on the whole object.
//!
//! The settings are UI state kept between frames; "Scatter" sends one [`EditRequest::Scatter`],
//! which the shell runs as a single undo-able command. The seed advances after each use so that
//! scattering twice does not pile identical parts on top of each other.

use egui::{Button, ComboBox, DragValue, RichText, Ui};
use space3d_core::{GreebleStyle, Node, ScatterParams};

use super::PropertiesPanel;
use crate::outliner::EditRequest;
use crate::strings::{self, GreebleText};
use crate::theme;

/// What the user set in the section so far.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct GreebleChoice {
    params: ScatterParams,
    /// `true` to scatter on every face even when one is selected.
    whole: bool,
}

impl PropertiesPanel {
    pub(super) fn greebles(
        &mut self,
        ui: &mut Ui,
        node: &Node,
        faces: &[u32],
        requests: &mut Vec<EditRequest>,
    ) {
        let text = strings::greeble_text;
        let mut choice = self.greebles;
        // Without a selected face the only possible scope is the whole object.
        let whole = choice.whole || faces.is_empty();

        ui.label(RichText::new(text(GreebleText::Title)).strong());
        ui.label(
            RichText::new(text(GreebleText::Hint))
                .small()
                .color(theme::text_dim()),
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let on_face = ui
                .add_enabled(
                    !faces.is_empty(),
                    egui::Button::selectable(!whole, text(GreebleText::Face)),
                )
                .on_hover_text(text(GreebleText::FaceHint));
            self.mark("greeble-face", &on_face);
            let all = ui
                .selectable_label(whole, text(GreebleText::Whole))
                .on_hover_text(text(GreebleText::WholeHint));
            self.mark("greeble-whole", &all);
            if on_face.clicked() {
                choice.whole = false;
            }
            if all.clicked() {
                choice.whole = true;
            }
        });

        let p = &mut choice.params;
        ui.horizontal(|ui| {
            ui.label(text(GreebleText::Style));
            let combo = ComboBox::from_id_salt(("greeble-style", node.id.raw()))
                .selected_text(strings::greeble_style(p.style))
                .show_ui(ui, |ui| {
                    for style in GreebleStyle::ALL {
                        let label = strings::greeble_style(style);
                        if ui.selectable_label(p.style == style, label).clicked() {
                            p.style = style;
                        }
                    }
                });
            self.mark("greeble-style", &combo.response);
        });
        ui.horizontal(|ui| {
            ui.label(text(GreebleText::Density))
                .on_hover_text(text(GreebleText::DensityHint));
            let field = ui.add(
                DragValue::new(&mut p.density)
                    .speed(0.05)
                    .fixed_decimals(2)
                    .range(ScatterParams::DENSITY),
            );
            self.mark("greeble-density", &field);
        });
        ui.horizontal(|ui| {
            let hint = text(GreebleText::SizeHint);
            ui.label(text(GreebleText::MinSize)).on_hover_text(&hint);
            let min = ui.add(
                DragValue::new(&mut p.min_size)
                    .speed(0.005)
                    .fixed_decimals(3)
                    .range(ScatterParams::SIZE),
            );
            self.mark("greeble-min-size", &min);
            ui.label(text(GreebleText::MaxSize)).on_hover_text(&hint);
            let max = ui.add(
                DragValue::new(&mut p.max_size)
                    .speed(0.005)
                    .fixed_decimals(3)
                    .range(ScatterParams::SIZE),
            );
            self.mark("greeble-max-size", &max);
            // Keep `min <= max` whichever field was just edited.
            if min.changed() {
                p.max_size = p.max_size.max(p.min_size);
            } else if max.changed() {
                p.min_size = p.min_size.min(p.max_size);
            }
        });
        ui.horizontal(|ui| {
            ui.label(text(GreebleText::Seed));
            let seed = ui.add(DragValue::new(&mut p.seed).speed(1.0));
            self.mark("greeble-seed", &seed);
        });

        ui.add_space(2.0);
        let apply = ui.add(Button::new(text(GreebleText::Apply)));
        self.mark("greeble-apply", &apply);
        if apply.clicked() {
            requests.push(EditRequest::Scatter {
                node: node.id,
                faces: if whole { Vec::new() } else { faces.to_vec() },
                params: choice.params,
            });
            choice.params.seed = choice.params.seed.wrapping_add(1);
        }
        self.greebles = choice;
    }
}
