//! The "Light" section of the Properties panel: kind, colour, intensity and size of a light.
//!
//! Same editing model as the star: a value being edited is kept in a draft and shown live
//! ([`EditRequest::PreviewLight`]) while the mouse button or a text field is held; when it is
//! released the whole change is sent as one [`EditRequest::SetLight`], one undo step.

use egui::{ComboBox, DragValue, RichText, Ui};
use space3d_core::{LightKind, LightParams, MAX_LIGHT_SIZE, MAX_SUN_DIAMETER, Node};

use super::materials::color_picker;
use super::{Outcome, PropertiesPanel};
use crate::outliner::EditRequest;
use crate::strings::{self, LightText};
use crate::theme;

impl PropertiesPanel {
    /// Shows the section of a light node; `false` (nothing shown) for any other node.
    pub(super) fn light(
        &mut self,
        ui: &mut Ui,
        node: &Node,
        requests: &mut Vec<EditRequest>,
    ) -> bool {
        let Some(stored) = node.light else {
            self.light_draft = None;
            return false;
        };
        let mut l = match self.light_draft {
            Some((id, draft)) if id == node.id => draft,
            _ => stored,
        };
        let mut out = Outcome::default();
        let mut commit = false;

        ui.label(RichText::new(strings::light(LightText::Title)).strong());
        ui.label(
            RichText::new(strings::light(LightText::Hint))
                .small()
                .color(theme::text_dim()),
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(strings::light(LightText::Kind));
            let shown = ComboBox::from_id_salt("light-kind")
                .selected_text(strings::light_kind_name(l.kind))
                .show_ui(ui, |ui| {
                    for kind in LightKind::ALL {
                        let name = strings::light_kind_name(kind);
                        if ui.selectable_label(l.kind == kind, name).clicked() && l.kind != kind {
                            // A new kind starts from its own look, keeping the colour.
                            l = LightParams {
                                color: l.color,
                                ..LightParams::new(kind)
                            };
                            commit = true;
                        }
                    }
                });
            self.mark("light-kind", &shown.response);
        });
        ui.horizontal(|ui| {
            ui.label(strings::light(LightText::Color));
            let (changed, response) = color_picker(ui, &mut l.color);
            self.mark("light-color", &response);
            out.edited |= changed;
            out.released |= response.lost_focus();
        });
        ui.horizontal(|ui| {
            ui.label(strings::light(LightText::Intensity))
                .on_hover_text(strings::light(LightText::IntensityHint));
            let speed = (l.intensity * 0.02).max(0.02);
            let drag = ui.add(
                DragValue::new(&mut l.intensity)
                    .speed(speed)
                    .fixed_decimals(2)
                    .range(0.0..=l.kind.max_intensity()),
            );
            out.field("light-intensity".into(), &drag);
        });
        match l.kind {
            LightKind::Sun => size(
                ui,
                (LightText::SunSize, Some(LightText::SunSizeHint)),
                (&mut l.size, 0.0..=MAX_SUN_DIAMETER, "°"),
                "size",
                &mut out,
            ),
            LightKind::Point => size(
                ui,
                (LightText::PointSize, Some(LightText::PointSizeHint)),
                (&mut l.size, 0.0..=MAX_LIGHT_SIZE, ""),
                "size",
                &mut out,
            ),
            LightKind::Area => {
                size(
                    ui,
                    (LightText::Width, Some(LightText::AreaHint)),
                    (&mut l.size, 0.01..=MAX_LIGHT_SIZE, ""),
                    "size",
                    &mut out,
                );
                size(
                    ui,
                    (LightText::Height, Some(LightText::AreaHint)),
                    (&mut l.height, 0.01..=MAX_LIGHT_SIZE, ""),
                    "height",
                    &mut out,
                );
            }
        }

        #[cfg(test)]
        self.marks.append(&mut out.marks);
        let pending = self.light_draft.is_some();
        if commit {
            self.light_draft = None;
            if l != stored {
                requests.push(EditRequest::SetLight(node.id, l));
            }
        } else if out.edited || pending {
            // Held mouse button or focused text field: the edit goes on, show it live.
            let busy = ui.input(|i| i.pointer.any_down()) || ui.ctx().egui_wants_keyboard_input();
            if busy {
                self.light_draft = Some((node.id, l));
                requests.push(EditRequest::PreviewLight(node.id, l));
            } else {
                self.light_draft = None;
                if l != stored {
                    requests.push(EditRequest::SetLight(node.id, l));
                }
            }
        }
        true
    }
}

/// A size field (`suffix` is the unit shown after the number).
fn size(
    ui: &mut Ui,
    (label, hint): (LightText, Option<LightText>),
    (value, range, suffix): (&mut f32, std::ops::RangeInclusive<f32>, &str),
    name: &str,
    out: &mut Outcome,
) {
    ui.horizontal(|ui| {
        let text = ui.label(strings::light(label));
        if let Some(hint) = hint {
            text.on_hover_text(strings::light(hint));
        }
        let speed = (*value * 0.02).max(0.01);
        let drag = ui.add(
            DragValue::new(value)
                .speed(speed)
                .fixed_decimals(2)
                .suffix(suffix)
                .range(range),
        );
        out.field(format!("light-{name}"), &drag);
    });
}
