//! The "Post-processing" section of the Properties panel: the bloom (threshold, intensity,
//! radius) and the temporal anti-aliasing (history).
//!
//! Same editing model as the ambient occlusion: a value being edited is kept in a draft and shown
//! live ([`EditRequest::PreviewPost`]) while the mouse button or a text field is held; when it is
//! released the whole change is sent as one [`EditRequest::SetPost`], one undo step. The
//! checkboxes and reset are discrete: one click, one step.

use egui::{Button, Checkbox, DragValue, RichText, Ui};
use space3d_core::{MAX_BLOOM_INTENSITY, MAX_TAA_FEEDBACK, PostParams, Scene};

use super::{Outcome, PropertiesPanel};
use crate::outliner::EditRequest;
use crate::strings::{self, PostText};
use crate::theme;

/// A number field with a label and a hover hint.
fn field(
    ui: &mut Ui,
    (label, hint): (PostText, PostText),
    (value, hi): (&mut f32, f32),
    name: &str,
    out: &mut Outcome,
) {
    ui.horizontal(|ui| {
        ui.label(strings::post(label))
            .on_hover_text(strings::post(hint));
        let drag = ui.add(
            DragValue::new(value)
                .speed(0.01)
                .fixed_decimals(2)
                .range(0.0..=hi),
        );
        out.field(format!("post-{name}"), &drag);
    });
}

impl PropertiesPanel {
    pub(super) fn post(&mut self, ui: &mut Ui, scene: &Scene, requests: &mut Vec<EditRequest>) {
        let stored = *scene.post();
        let mut p = self.post_draft.unwrap_or(stored);
        let mut out = Outcome::default();
        let mut commit = false;

        ui.label(RichText::new(strings::post(PostText::Title)).strong());
        ui.label(
            RichText::new(strings::post(PostText::Hint))
                .small()
                .color(theme::text_dim()),
        );
        ui.add_space(4.0);
        let bloom = ui
            .add(Checkbox::new(&mut p.bloom, strings::post(PostText::Bloom)))
            .on_hover_text(strings::post(PostText::BloomHint));
        self.mark("post-bloom", &bloom);
        commit |= bloom.changed();
        if p.bloom {
            field(
                ui,
                (PostText::Threshold, PostText::ThresholdHint),
                (&mut p.bloom_threshold, 1.0),
                "threshold",
                &mut out,
            );
            field(
                ui,
                (PostText::Intensity, PostText::IntensityHint),
                (&mut p.bloom_intensity, MAX_BLOOM_INTENSITY),
                "intensity",
                &mut out,
            );
            field(
                ui,
                (PostText::Radius, PostText::RadiusHint),
                (&mut p.bloom_radius, 1.0),
                "radius",
                &mut out,
            );
        }
        let taa = ui
            .add(Checkbox::new(&mut p.taa, strings::post(PostText::Taa)))
            .on_hover_text(strings::post(PostText::TaaHint));
        self.mark("post-taa", &taa);
        commit |= taa.changed();
        if p.taa {
            field(
                ui,
                (PostText::Feedback, PostText::FeedbackHint),
                (&mut p.taa_feedback, MAX_TAA_FEEDBACK),
                "feedback",
                &mut out,
            );
        }
        let reset = ui.add(Button::new(strings::post(PostText::Reset)));
        self.mark("post-reset", &reset);
        if reset.clicked() {
            p = PostParams::default();
            commit = true;
        }

        #[cfg(test)]
        self.marks.append(&mut out.marks);
        let pending = self.post_draft.is_some();
        if commit {
            self.post_draft = None;
            if p != stored {
                requests.push(EditRequest::SetPost(p));
            }
        } else if out.edited || pending {
            // Held mouse button or focused text field: the edit goes on, show it live.
            let busy = ui.input(|i| i.pointer.any_down()) || ui.ctx().egui_wants_keyboard_input();
            if busy {
                self.post_draft = Some(p);
                requests.push(EditRequest::PreviewPost(p));
            } else {
                self.post_draft = None;
                if p != stored {
                    requests.push(EditRequest::SetPost(p));
                }
            }
        }
    }
}
