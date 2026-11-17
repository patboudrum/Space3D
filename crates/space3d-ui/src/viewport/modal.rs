//! Operators started from the keyboard (B bevel, I inset, Shift+E extrude): moving the mouse sideways
//! sets the value with a live preview; a click or Enter applies it, Escape cancels.

use egui::{Align2, FontId, Key, Modifiers, PointerButton, Pos2, Rect, Ui};
use space3d_core::MeshOp;

use super::face_tools::op_request;
use super::{ViewportContext, ViewportPanel};
use crate::outliner::EditRequest;
use crate::{strings, theme};

/// Screen points the pointer travels (sideways) for the value to change by one unit.
const POINTS_PER_UNIT: f32 = 100.0;

/// An operator waiting for its value.
#[derive(Debug, Clone, Copy)]
pub(super) struct Modal {
    op: MeshOp,
    /// Where the pointer was when the operator started.
    origin: Pos2,
    /// The value at that moment.
    base: f64,
    /// The value last previewed, to send a preview only when it changed.
    last: Option<f64>,
}

impl ViewportPanel {
    /// Shortcut that starts an operator, if one was pressed and the selection allows it.
    pub(super) fn start_modal_on_key(&mut self, ui: &Ui, rect: Rect, ctx: &ViewportContext) {
        let op = ui.input_mut(|i| {
            if i.consume_key(Modifiers::SHIFT, Key::E) {
                Some(MeshOp::Extrude)
            } else if i.consume_key(Modifiers::NONE, Key::I) {
                Some(MeshOp::Inset)
            } else if i.consume_key(Modifiers::NONE, Key::B) {
                Some(MeshOp::Bevel)
            } else {
                None
            }
        });
        let Some(op) = op else { return };
        let base = self.amounts.get(op);
        if op_request(self.mode, ctx, op, base, &self.amounts).is_some() {
            let origin = ui
                .input(|i| i.pointer.latest_pos())
                .unwrap_or(rect.center());
            self.modal = Some(Modal {
                op,
                origin,
                base,
                last: None,
            });
        }
    }

    /// One frame of the operator in progress: follows the pointer, applies or cancels.
    pub(super) fn run_modal(
        &mut self,
        ui: &Ui,
        response: &egui::Response,
        rect: Rect,
        ctx: &ViewportContext,
        out: &mut Vec<EditRequest>,
    ) {
        let Some(mut modal) = self.modal else { return };
        let (escape, enter, pointer) = ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::Escape),
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.pointer.latest_pos(),
            )
        });
        let dx = pointer.map_or(0.0, |p| p.x - modal.origin.x);
        let amount = ((modal.base + f64::from(dx / POINTS_PER_UNIT)) * 100.0).round() / 100.0;
        let request = op_request(self.mode, ctx, modal.op, amount, &self.amounts);
        let (Some(request), false) = (request, escape) else {
            // Cancelled, or the selection the operator worked on is gone.
            self.modal = None;
            out.push(EditRequest::CancelPreview);
            return;
        };
        if enter || response.clicked_by(PointerButton::Primary) {
            self.amounts.set(modal.op, amount);
            self.modal = None;
            out.push(request);
            return;
        }
        if modal.last != Some(amount) {
            out.push(EditRequest::PreviewOp(Box::new(request)));
            modal.last = Some(amount);
            self.modal = Some(modal);
        }
        ui.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        let name = match modal.op {
            MeshOp::Extrude => strings::op_extrude(),
            MeshOp::Inset => strings::op_inset(),
            MeshOp::Bevel => strings::op_bevel(),
        };
        let galley = ui.painter().layout_no_wrap(
            strings::op_modal(&name, amount),
            FontId::proportional(13.0),
            theme::WARNING,
        );
        let at = Align2::CENTER_TOP
            .anchor_size(rect.center_top() + egui::vec2(0.0, 40.0), galley.size());
        ui.painter().rect_filled(
            at.expand2(egui::vec2(8.0, 4.0)),
            4.0,
            theme::BG_DEEP.gamma_multiply(0.85),
        );
        ui.painter().galley(at.min, galley, theme::WARNING);
    }
}
