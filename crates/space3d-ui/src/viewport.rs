//! The 3D viewport panel: shows the texture rendered by the app and turns mouse / keyboard
//! input into camera gestures. The UI never touches the renderer; it only reports what the user did.

use egui::{Align2, FontId, Key, PointerButton, Rect, Sense, TextureId, Ui, Vec2, pos2};

use crate::{strings, theme};

/// Pinch / Ctrl+scroll zoom factor to scroll-point equivalent (`ln(factor) * this`).
const PINCH_TO_SCROLL: f32 = 400.0;

/// What the user did in the viewport during one frame, in physical pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ViewportFrame {
    /// Size the image should be rendered at, in physical pixels.
    pub size_px: [u32; 2],
    /// Orbit drag since last frame.
    pub orbit: [f32; 2],
    /// Pan drag since last frame.
    pub pan: [f32; 2],
    /// Zoom amount (positive = zoom in), in scroll points.
    pub zoom: f32,
    /// The user asked to go back to the default view.
    pub reset: bool,
}

/// State of the viewport panel between frames.
#[derive(Debug, Default)]
pub(crate) struct ViewportPanel {
    texture: Option<TextureId>,
    frame: Option<ViewportFrame>,
}

impl ViewportPanel {
    /// Texture holding the latest rendered image (`None` until the app has rendered one).
    pub fn set_texture(&mut self, texture: Option<TextureId>) {
        self.texture = texture;
    }

    /// Input gathered while drawing this frame; `None` if the viewport was not visible.
    pub fn take_frame(&mut self) -> Option<ViewportFrame> {
        self.frame.take()
    }

    /// Forgets last frame's input (call once at the start of each shell frame).
    pub fn begin_frame(&mut self) {
        self.frame = None;
    }

    /// Draws the viewport and records the gestures.
    pub fn show(&mut self, ui: &mut Ui) {
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::click_and_drag());
        let ppp = ui.ctx().pixels_per_point();

        match self.texture {
            Some(texture) => {
                ui.painter().image(
                    texture,
                    rect,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
            None => {
                ui.painter().rect_filled(rect, 0.0, theme::BG_DEEP);
            }
        }
        let hint = ui.painter().layout_no_wrap(
            strings::viewport_hint().to_owned(),
            FontId::proportional(11.5),
            theme::TEXT,
        );
        let hint_rect = Align2::LEFT_TOP
            .anchor_size(rect.left_top() + Vec2::new(10.0, 10.0), hint.size())
            .expand2(Vec2::new(6.0, 3.0));
        ui.painter()
            .rect_filled(hint_rect, 4.0, theme::BG_DEEP.gamma_multiply(0.8));
        ui.painter()
            .galley(hint_rect.min + Vec2::new(6.0, 3.0), hint, theme::TEXT);

        let mut frame = ViewportFrame {
            size_px: [
                (rect.width() * ppp).round().max(1.0) as u32,
                (rect.height() * ppp).round().max(1.0) as u32,
            ],
            ..Default::default()
        };

        let (shift, alt) = ui.input(|i| (i.modifiers.shift, i.modifiers.alt));
        let gesture_button = response.dragged_by(PointerButton::Middle)
            || (alt && response.dragged_by(PointerButton::Primary));
        if gesture_button {
            let delta = response.drag_delta() * ppp;
            if shift {
                frame.pan = [delta.x, delta.y];
            } else {
                frame.orbit = [delta.x, delta.y];
            }
        }
        if response.hovered() {
            ui.input(|i| {
                frame.zoom = i.smooth_scroll_delta.y + i.zoom_delta().ln() * PINCH_TO_SCROLL;
                frame.reset = i.key_pressed(Key::Home);
            });
        }
        self.frame = Some(frame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput, pos2};

    fn frame(
        ctx: &egui::Context,
        panel: &mut ViewportPanel,
        events: Vec<Event>,
        mods: Modifiers,
    ) -> ViewportFrame {
        let mut events = events;
        events.insert(0, Event::ModifiersChanged(mods));
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(400.0, 300.0))),
            events,
            ..Default::default()
        };
        panel.begin_frame();
        let mut output = ctx.run_ui(input, |ui| panel.show(ui));
        output.textures_delta.clear(); // no GPU in tests
        panel.take_frame().expect("viewport drew")
    }

    fn button(pressed: bool, mods: Modifiers) -> Event {
        Event::PointerButton {
            pos: pos2(100.0, 100.0),
            button: PointerButton::Middle,
            pressed,
            modifiers: mods,
        }
    }

    fn drag(mods: Modifiers) -> ViewportFrame {
        let ctx = egui::Context::default();
        let mut panel = ViewportPanel::default();
        frame(
            &ctx,
            &mut panel,
            vec![Event::PointerMoved(pos2(100.0, 100.0))],
            mods,
        );
        frame(&ctx, &mut panel, vec![button(true, mods)], mods);
        frame(
            &ctx,
            &mut panel,
            vec![Event::PointerMoved(pos2(110.0, 90.0))],
            mods,
        );
        frame(
            &ctx,
            &mut panel,
            vec![Event::PointerMoved(pos2(130.0, 80.0))],
            mods,
        )
    }

    #[test]
    fn reports_size_in_pixels() {
        let ctx = egui::Context::default();
        let mut panel = ViewportPanel::default();
        let f = frame(&ctx, &mut panel, vec![], Modifiers::NONE);
        assert_eq!(f.size_px, [400, 300]);
    }

    #[test]
    fn middle_drag_orbits_and_shift_middle_drag_pans() {
        let orbit = drag(Modifiers::NONE);
        assert!(orbit.orbit[0] > 0.0 && orbit.orbit[1] < 0.0, "{orbit:?}");
        assert_eq!(orbit.pan, [0.0, 0.0]);
        let pan = drag(Modifiers::SHIFT);
        assert!(pan.pan[0] > 0.0 && pan.pan[1] < 0.0, "{pan:?}");
        assert_eq!(pan.orbit, [0.0, 0.0]);
    }

    #[test]
    fn hidden_viewport_reports_nothing() {
        let mut panel = ViewportPanel::default();
        panel.begin_frame();
        assert!(panel.take_frame().is_none());
    }
}
