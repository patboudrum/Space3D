//! The "Camera" section of the Properties panel: focal length, depth of field, aperture, focus.
//!
//! Same editing model as the world: a value being edited is kept in a draft and shown live
//! ([`EditRequest::PreviewLens`]) while the mouse button or a text field is held; when it is
//! released the whole change is sent as one [`EditRequest::SetLens`], one undo step. Checkboxes
//! and reset are discrete: one click, one step.

use egui::{Button, Checkbox, DragValue, RichText, Ui};
use space3d_core::{F_STOP_RANGE, FOCAL_RANGE, FOCUS_RANGE, LensParams, Scene};

use super::{Outcome, PropertiesPanel};
use crate::outliner::EditRequest;
use crate::strings::{self, LensText};
use crate::theme;

impl PropertiesPanel {
    pub(super) fn lens(&mut self, ui: &mut Ui, scene: &Scene, requests: &mut Vec<EditRequest>) {
        let stored = *scene.lens();
        let mut l = self.lens_draft.unwrap_or(stored);
        let mut out = Outcome::default();
        let mut commit = false;

        ui.label(RichText::new(strings::lens(LensText::Title)).strong());
        ui.label(
            RichText::new(strings::lens(LensText::Hint))
                .small()
                .color(theme::text_dim()),
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(strings::lens(LensText::Focal))
                .on_hover_text(strings::lens(LensText::FocalHint));
            let drag = ui.add(
                DragValue::new(&mut l.focal_mm)
                    .speed(0.5)
                    .fixed_decimals(0)
                    .suffix(" mm")
                    .range(FOCAL_RANGE.0..=FOCAL_RANGE.1),
            );
            out.field("lens-focal".into(), &drag);
        });
        ui.label(
            RichText::new(strings::lens_fov(l.fov_y().to_degrees()))
                .small()
                .color(theme::text_dim()),
        );
        let dof = ui
            .add(Checkbox::new(&mut l.dof, strings::lens(LensText::Dof)))
            .on_hover_text(strings::lens(LensText::DofHint));
        self.mark("lens-dof", &dof);
        commit |= dof.changed();
        if l.dof {
            ui.horizontal(|ui| {
                ui.label(strings::lens(LensText::FStop))
                    .on_hover_text(strings::lens(LensText::FStopHint));
                let drag = ui.add(
                    DragValue::new(&mut l.f_stop)
                        .speed(0.05)
                        .fixed_decimals(1)
                        .prefix("f/")
                        .range(F_STOP_RANGE.0..=F_STOP_RANGE.1),
                );
                out.field("lens-fstop".into(), &drag);
            });
            let auto = ui
                .add(Checkbox::new(
                    &mut l.auto_focus,
                    strings::lens(LensText::AutoFocus),
                ))
                .on_hover_text(strings::lens(LensText::AutoFocusHint));
            self.mark("lens-auto-focus", &auto);
            commit |= auto.changed();
            if !l.auto_focus {
                ui.horizontal(|ui| {
                    ui.label(strings::lens(LensText::Focus))
                        .on_hover_text(strings::lens(LensText::FocusHint));
                    let speed = (l.focus_distance * 0.02).max(0.01);
                    let drag = ui.add(
                        DragValue::new(&mut l.focus_distance)
                            .speed(speed)
                            .fixed_decimals(2)
                            .range(FOCUS_RANGE.0..=FOCUS_RANGE.1),
                    );
                    out.field("lens-focus".into(), &drag);
                });
            }
        }
        let reset = ui.add(Button::new(strings::lens(LensText::Reset)));
        self.mark("lens-reset", &reset);
        if reset.clicked() {
            l = LensParams::default();
            commit = true;
        }

        #[cfg(test)]
        self.marks.append(&mut out.marks);
        let pending = self.lens_draft.is_some();
        if commit {
            self.lens_draft = None;
            if l != stored {
                requests.push(EditRequest::SetLens(l));
            }
        } else if out.edited || pending {
            // Held mouse button or focused text field: the edit goes on, show it live.
            let busy = ui.input(|i| i.pointer.any_down()) || ui.ctx().egui_wants_keyboard_input();
            if busy {
                self.lens_draft = Some(l);
                requests.push(EditRequest::PreviewLens(l));
            } else {
                self.lens_draft = None;
                if l != stored {
                    requests.push(EditRequest::SetLens(l));
                }
            }
        }
    }
}
