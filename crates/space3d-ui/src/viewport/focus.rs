//! Keyboard access to the 3D view: it takes part in the Tab order, shows a focus ring (and a
//! reminder of its keys) when it was reached by keyboard, and while it has the focus the arrows,
//! `+` / `-` and `Home` drive the camera and the shortcuts of the keymap work without the pointer.

use egui::{
    Align2, EventFilter, FontId, Key, Pos2, Rect, Response, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, WidgetType,
};

use super::{GizmoMode, ViewportContext, ViewportFrame, ViewportPanel};
use crate::{strings, theme};

/// Orbit / pan step of one arrow key press, in points (as if the pointer dragged that far).
const ARROW_STEP: f32 = 16.0;
/// Zoom step of one `+` / `-` key press, in scroll points.
const ZOOM_STEP: f32 = 40.0;

/// A small text box over the viewport (the cheat-sheets and the selection info).
pub(super) fn overlay_label(ui: &Ui, text: String, anchor: Align2, at: Pos2) {
    let galley = ui.painter().layout_no_wrap(
        text,
        FontId::proportional(theme::scaled(11.5)),
        theme::text(),
    );
    let box_rect = anchor
        .anchor_size(at, galley.size())
        .expand2(Vec2::new(6.0, 3.0));
    ui.painter()
        .rect_filled(box_rect, 4.0, theme::bg_deep().gamma_multiply(0.8));
    ui.painter()
        .galley(box_rect.min + Vec2::new(6.0, 3.0), galley, theme::text());
}

impl ViewportPanel {
    /// The selected object and the tool, as one line (also the state a screen reader hears).
    pub(super) fn state_text(&self, ctx: &ViewportContext) -> String {
        let name = ctx
            .selection
            .and_then(|id| ctx.scene.node(id))
            .map(|n| n.name.as_str());
        let tool = match self.tool {
            GizmoMode::Move => strings::tool_move(),
            GizmoMode::Rotate => strings::tool_rotate(),
            GizmoMode::Scale => strings::tool_scale(),
        };
        strings::viewport_state(name, &tool)
    }

    /// Whether the view was reached by keyboard and shows its focus ring (shell tests).
    #[cfg(test)]
    pub fn shows_keyboard_focus(&self) -> bool {
        self.keyboard_focus
    }

    /// Asks for the keyboard focus to move to the view on the next frame it is drawn (the
    /// "Go to the 3D view" command); the ring and the reminder of its keys show.
    pub fn request_focus(&mut self) {
        self.focus_wanted = true;
    }

    /// Names the view for screen readers and follows its focus: arrows stay with the camera
    /// instead of moving the focus, and a focus given by Tab or a screen reader is remembered so
    /// that the ring shows (until the pointer presses the view).
    pub(super) fn track_focus(&mut self, ui: &Ui, response: &Response, state: &str) {
        response.widget_info(|| {
            let label = format!("{}, {state}", strings::viewport_name());
            WidgetInfo::labeled(WidgetType::Other, true, label)
        });
        if std::mem::take(&mut self.focus_wanted) {
            response.request_focus();
            self.keyboard_focus = true;
        }
        if !response.has_focus() {
            self.keyboard_focus = false;
            return;
        }
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                response.id,
                EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..Default::default()
                },
            );
        });
        if response.is_pointer_button_down_on() {
            self.keyboard_focus = false;
        } else if response.gained_focus() {
            // Tab, or a screen reader: egui never gives the focus on a click.
            self.keyboard_focus = true;
        }
    }

    /// Whether the keyboard is the view's: no other widget has the focus and the pointer is
    /// over the view, or the view was given the focus by keyboard.
    pub(super) fn owns_keyboard(&self, ui: &Ui, response: &Response) -> bool {
        match ui.memory(|m| m.focused()) {
            None => response.hovered(),
            Some(id) if id == response.id => response.hovered() || self.keyboard_focus,
            Some(_) => false,
        }
    }

    /// The camera gestures of the keyboard, added to `frame`.
    pub(super) fn keyboard_camera(&self, ui: &Ui, ppp: f32, frame: &mut ViewportFrame) {
        ui.input(|i| {
            if i.modifiers.ctrl || i.modifiers.alt || i.modifiers.command {
                return;
            }
            let pressed = |key: Key| i.key_pressed(key);
            let step = ARROW_STEP * ppp;
            let dx = f32::from(pressed(Key::ArrowRight)) - f32::from(pressed(Key::ArrowLeft));
            let dy = f32::from(pressed(Key::ArrowDown)) - f32::from(pressed(Key::ArrowUp));
            let target = if i.modifiers.shift {
                &mut frame.pan
            } else {
                &mut frame.orbit
            };
            target[0] += dx * step;
            target[1] += dy * step;
            let zoom_in = pressed(Key::Plus) || pressed(Key::Equals) || pressed(Key::PageUp);
            let zoom_out = pressed(Key::Minus) || pressed(Key::PageDown);
            frame.zoom += (f32::from(zoom_in) - f32::from(zoom_out)) * ZOOM_STEP;
            frame.reset |= pressed(Key::Home);
        });
    }

    /// The focus ring and the reminder of the keys, when the view was reached by keyboard.
    /// Two lines (light over dark) so that it shows on any image; the shape, not only the
    /// colour, tells the focus.
    pub(super) fn draw_focus(&self, ui: &Ui, rect: Rect, state: String) {
        if !self.keyboard_focus {
            return;
        }
        let ring = ui.visuals().selection.stroke;
        let width = theme::scaled(2.0).max(ring.width) + 1.0;
        let painter = ui.painter();
        painter.rect_stroke(
            rect,
            0.0,
            Stroke::new(width, theme::bg_deep()),
            StrokeKind::Inside,
        );
        painter.rect_stroke(
            rect.shrink(1.0),
            0.0,
            Stroke::new(width - 1.0, ring.color),
            StrokeKind::Inside,
        );
        // What a screen reader says, for the others too: the selection and the tool.
        overlay_label(
            ui,
            state,
            Align2::LEFT_BOTTOM,
            rect.left_bottom() + Vec2::new(10.0, -theme::scaled(64.0)),
        );
        overlay_label(
            ui,
            strings::viewport_keys_hint(),
            // Above the gesture cheat-sheet, clear of the toolbar at the top.
            Align2::LEFT_BOTTOM,
            rect.left_bottom() + Vec2::new(10.0, -theme::scaled(36.0)),
        );
    }
}
