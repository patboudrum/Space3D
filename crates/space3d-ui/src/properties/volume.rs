//! The "Volume" section of the Properties panel: shape, colour, density, glow, soft edge and
//! noise of a local volume of haze (a group node with a medium).
//!
//! A number being dragged or typed is kept in a draft and shown in the fields; when the mouse
//! button or the text field is released the whole change is sent as one
//! [`EditRequest::SetVolume`], one undo step. The shape list is discrete: one pick, one step.
//! There is no live preview: only the path tracer draws the medium, and the viewport's outline
//! does not depend on these settings.

use egui::emath::Numeric;
use egui::{ComboBox, DragValue, RichText, Ui};
use space3d_core::{
    MAX_FOG_GLOW, MAX_NOISE_OCTAVES, MAX_NOISE_SCALE, Node, VOLUME_DENSITY_RANGE, VolumeShape,
};

use super::materials::color_picker;
use super::{Outcome, PropertiesPanel};
use crate::outliner::EditRequest;
use crate::strings::{self, VolumeText};
use crate::theme;

/// A number field with a label, a hover hint and a log-like drag speed (a whole number when
/// `decimals` is 0).
fn field<N: Numeric>(
    ui: &mut Ui,
    (label, hint): (VolumeText, VolumeText),
    (value, range, decimals): (&mut N, std::ops::RangeInclusive<N>, usize),
    name: &str,
    out: &mut Outcome,
) {
    ui.horizontal(|ui| {
        ui.label(strings::volume(label))
            .on_hover_text(strings::volume(hint));
        let floor = if decimals == 0 { 0.05 } else { 0.01 };
        let speed = (value.to_f64().abs() * 0.02).max(floor);
        let drag = ui.add(
            DragValue::new(value)
                .speed(speed)
                .fixed_decimals(decimals)
                .range(range),
        );
        out.field(format!("volume-{name}"), &drag);
    });
}

impl PropertiesPanel {
    /// Shows the section of a volume node; `false` (nothing shown) for any other node.
    pub(super) fn volume(
        &mut self,
        ui: &mut Ui,
        node: &Node,
        requests: &mut Vec<EditRequest>,
    ) -> bool {
        let Some(stored) = node.volume else {
            self.volume_draft = None;
            return false;
        };
        let mut v = match self.volume_draft {
            Some((id, draft)) if id == node.id => draft,
            _ => stored,
        };
        let mut out = Outcome::default();
        let mut commit = false;

        ui.label(RichText::new(strings::volume(VolumeText::Title)).strong());
        ui.label(
            RichText::new(strings::volume(VolumeText::Hint))
                .small()
                .color(theme::text_dim()),
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(strings::volume(VolumeText::Shape));
            let shown = ComboBox::from_id_salt("volume-shape")
                .selected_text(strings::volume_shape_name(v.shape))
                .show_ui(ui, |ui| {
                    for shape in VolumeShape::ALL {
                        let name = strings::volume_shape_name(shape);
                        if ui.selectable_label(v.shape == shape, name).clicked() && v.shape != shape
                        {
                            v.shape = shape;
                            commit = true;
                        }
                    }
                });
            self.mark("volume-shape", &shown.response);
        });
        ui.horizontal(|ui| {
            ui.label(strings::volume(VolumeText::Color))
                .on_hover_text(strings::volume(VolumeText::ColorHint));
            let (changed, response) = color_picker(ui, &mut v.color);
            self.mark("volume-color", &response);
            out.edited |= changed;
            out.released |= response.lost_focus();
        });
        ui.horizontal(|ui| {
            ui.label(strings::volume(VolumeText::Density))
                .on_hover_text(strings::volume(VolumeText::DensityHint));
            let speed = (v.density * 0.02).max(0.001);
            let drag = ui.add(
                DragValue::new(&mut v.density)
                    .speed(speed)
                    .fixed_decimals(3)
                    .range(VOLUME_DENSITY_RANGE.0..=VOLUME_DENSITY_RANGE.1),
            );
            out.field("volume-density".into(), &drag);
        });
        ui.horizontal(|ui| {
            ui.label(strings::volume(VolumeText::Glow))
                .on_hover_text(strings::volume(VolumeText::GlowHint));
            let drag = ui.add(
                DragValue::new(&mut v.glow)
                    .speed(0.01)
                    .fixed_decimals(2)
                    .range(0.0..=MAX_FOG_GLOW),
            );
            out.field("volume-glow".into(), &drag);
        });
        field(
            ui,
            (VolumeText::Edge, VolumeText::EdgeHint),
            (&mut v.edge, 0.0..=1.0, 2),
            "edge",
            &mut out,
        );
        field(
            ui,
            (VolumeText::Noise, VolumeText::NoiseHint),
            (&mut v.noise.amount, 0.0..=1.0, 2),
            "noise",
            &mut out,
        );
        if v.noise.amount > 0.0 {
            field(
                ui,
                (VolumeText::NoiseScale, VolumeText::NoiseScaleHint),
                (&mut v.noise.scale, 0.1..=MAX_NOISE_SCALE, 1),
                "noise-scale",
                &mut out,
            );
            field(
                ui,
                (VolumeText::NoiseOctaves, VolumeText::NoiseOctavesHint),
                (&mut v.noise.octaves, 1..=MAX_NOISE_OCTAVES, 0),
                "noise-octaves",
                &mut out,
            );
            field(
                ui,
                (VolumeText::NoiseSeed, VolumeText::NoiseSeedHint),
                (&mut v.noise.seed, 0..=u32::MAX, 0),
                "noise-seed",
                &mut out,
            );
        }

        #[cfg(test)]
        self.marks.append(&mut out.marks);
        let pending = self.volume_draft.is_some();
        if commit {
            self.volume_draft = None;
            if v != stored {
                requests.push(EditRequest::SetVolume(node.id, v));
            }
        } else if out.edited || pending {
            // Held mouse button or focused text field: the edit goes on in the draft.
            let busy = ui.input(|i| i.pointer.any_down()) || ui.ctx().egui_wants_keyboard_input();
            if busy {
                self.volume_draft = Some((node.id, v));
                requests.push(EditRequest::PreviewVolume(node.id, v));
            } else {
                self.volume_draft = None;
                if v != stored {
                    requests.push(EditRequest::SetVolume(node.id, v));
                }
            }
        }
        true
    }
}
