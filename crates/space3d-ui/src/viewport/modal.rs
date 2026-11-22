//! Operators started from the keyboard (B bevel, I inset, Shift+E extrude): moving the mouse sideways
//! sets the value with a live preview; a click or Enter applies it, Escape cancels. The wheel
//! changes the bevel segments, Ctrl snaps the value to tenths, typing digits sets it exactly.

use egui::{Align2, Event, FontId, Key, Modifiers, PointerButton, Pos2, Rect, Ui};
use space3d_core::{MAX_BEVEL_SEGMENTS, MeshOp};

use super::face_tools::op_request;
use super::{ViewportContext, ViewportPanel};
use crate::outliner::EditRequest;
use crate::{strings, theme};

/// Screen points the pointer travels (sideways) for the value to change by one unit.
const POINTS_PER_UNIT: f32 = 100.0;

/// Steps per unit the value snaps to while Ctrl is held (tenths).
const SNAP_PER_UNIT: f64 = 10.0;

/// Scroll points one notch of a line-based wheel stands for.
const POINTS_PER_LINE: f32 = 50.0;

/// Wheel travel (scroll points) that adds or removes one bevel segment.
const POINTS_PER_SEGMENT: f32 = 50.0;

/// An operator waiting for its value.
#[derive(Debug, Clone)]
pub(super) struct Modal {
    op: MeshOp,
    /// Where the pointer was when the operator started.
    origin: Pos2,
    /// The value at that moment.
    base: f64,
    /// The value and segments last previewed, to send a preview only when they changed.
    last: Option<(f64, u32)>,
    /// Bevel segments now (the wheel changes them; other operators ignore them).
    segments: u32,
    /// Wheel travel not yet turned into a segment.
    wheel: f32,
    /// What was typed: when not empty it replaces the pointer's value.
    typed: String,
}

impl Modal {
    /// The value the pointer (`dx` points from the start) or the typed text sets.
    fn amount(&self, dx: f32, snap: bool) -> f64 {
        if !self.typed.is_empty() {
            return self.typed.parse().unwrap_or(0.0);
        }
        let raw = self.base + f64::from(dx / POINTS_PER_UNIT);
        if snap {
            (raw * SNAP_PER_UNIT).round() / SNAP_PER_UNIT
        } else {
            (raw * 100.0).round() / 100.0
        }
    }

    /// Adds typed characters (digits, one point, a leading minus) and applies backspaces.
    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            match c {
                '0'..='9' => self.typed.push(c),
                '.' | ',' if !self.typed.contains('.') => self.typed.push('.'),
                '-' if self.typed.is_empty() => self.typed.push('-'),
                _ => {}
            }
        }
    }

    /// Turns wheel travel into segments, `1..=MAX_BEVEL_SEGMENTS` (bevel only).
    fn scroll(&mut self, points: f32) {
        if self.op != MeshOp::Bevel {
            return;
        }
        self.wheel += points;
        let steps = (self.wheel / POINTS_PER_SEGMENT).trunc();
        self.wheel -= steps * POINTS_PER_SEGMENT;
        self.segments = self
            .segments
            .saturating_add_signed(steps as i32)
            .clamp(1, MAX_BEVEL_SEGMENTS);
    }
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
                segments: self.amounts.shape.segments,
                wheel: 0.0,
                typed: String::new(),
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
        let Some(mut modal) = self.modal.take() else {
            return;
        };
        let (escape, enter, backspace, pointer, ctrl, wheel, text) = ui.input_mut(|i| {
            let text: String = i
                .events
                .iter()
                .filter_map(|e| match e {
                    Event::Text(t) => Some(t.as_str()),
                    _ => None,
                })
                .collect();
            let wheel: f32 = i
                .events
                .iter()
                .map(|e| match e {
                    Event::MouseWheel { unit, delta, .. } => match unit {
                        egui::MouseWheelUnit::Point => delta.y,
                        egui::MouseWheelUnit::Line => delta.y * POINTS_PER_LINE,
                        egui::MouseWheelUnit::Page => delta.y * POINTS_PER_LINE * 10.0,
                    },
                    _ => 0.0,
                })
                .sum();
            (
                i.consume_key(Modifiers::NONE, Key::Escape),
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::NONE, Key::Backspace),
                i.pointer.latest_pos(),
                i.modifiers.ctrl,
                wheel,
                text,
            )
        });
        modal.type_text(&text);
        if backspace {
            modal.typed.pop();
        }
        modal.scroll(wheel);
        let dx = pointer.map_or(0.0, |p| p.x - modal.origin.x);
        let amount = modal.amount(dx, ctrl);
        let mut amounts = self.amounts;
        amounts.shape.segments = modal.segments;
        let request = op_request(self.mode, ctx, modal.op, amount, &amounts);
        let (Some(request), false) = (request, escape) else {
            // Cancelled, or the selection the operator worked on is gone.
            out.push(EditRequest::CancelPreview);
            return;
        };
        if enter || response.clicked_by(PointerButton::Primary) {
            self.amounts = amounts;
            self.amounts.set(modal.op, amount);
            out.push(request);
            return;
        }
        if modal.last != Some((amount, modal.segments)) {
            out.push(EditRequest::PreviewOp(Box::new(request)));
            modal.last = Some((amount, modal.segments));
        }
        ui.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        let name = match modal.op {
            MeshOp::Extrude => strings::op_extrude(),
            MeshOp::Inset => strings::op_inset(),
            MeshOp::Bevel => strings::op_bevel(),
        };
        let value = if modal.typed.is_empty() {
            format!("{amount:.2}")
        } else {
            format!("{}_", modal.typed)
        };
        let bevel = modal.op == MeshOp::Bevel;
        let mut text = strings::op_modal(&name, &value);
        if bevel {
            text.push_str(" · ");
            text.push_str(&strings::op_modal_segments(modal.segments));
        }
        text.push('\n');
        text.push_str(&strings::op_modal_help(bevel));
        let galley = ui.painter().layout_no_wrap(
            text,
            FontId::proportional(theme::scaled(13.0)),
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
        self.modal = Some(modal);
    }
}
