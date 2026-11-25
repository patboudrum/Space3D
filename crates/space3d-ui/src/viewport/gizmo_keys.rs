//! The gizmo from the keyboard (E9.6h): Ctrl + arrows move, turn or scale the selection along an
//! axis by a fixed step, so the 3D view is usable without a pointer. One key press is one undo step.
//!
//! | Keys (with Ctrl, Shift = coarse) | Handle |
//! |---|---|
//! | Right / Left | X, forward / backward |
//! | Up / Down | Y |
//! | Page Up / Page Down | Z |
//! | Home / End | all axes (Scale tool only) |

use egui::{Key, Ui};

use super::gizmo::{self, Handle};
use super::{ViewportContext, ViewportPanel};
use crate::outliner::EditRequest;

/// Key, handle and direction of every gizmo step.
const STEPS: [(Key, Handle, bool); 8] = [
    (Key::ArrowRight, Handle::Axis(0), true),
    (Key::ArrowLeft, Handle::Axis(0), false),
    (Key::ArrowUp, Handle::Axis(1), true),
    (Key::ArrowDown, Handle::Axis(1), false),
    (Key::PageUp, Handle::Axis(2), true),
    (Key::PageDown, Handle::Axis(2), false),
    (Key::Home, Handle::Uniform, true),
    (Key::End, Handle::Uniform, false),
];

impl ViewportPanel {
    /// Does the gizmo step asked by the keyboard this frame, if any (the first key pressed).
    pub(super) fn gizmo_keys(
        &mut self,
        ui: &Ui,
        ctx: &ViewportContext,
        target: Option<&gizmo::Target>,
        out: &mut Vec<EditRequest>,
    ) {
        let Some(target) = target else {
            return;
        };
        if self.drag.is_some() {
            return;
        }
        let pressed = ui.input(|i| {
            if !i.modifiers.command || i.modifiers.alt {
                return None;
            }
            STEPS
                .into_iter()
                .find(|(key, ..)| i.key_pressed(*key))
                .map(|(_, handle, forward)| (handle, forward, i.modifiers.shift))
        });
        let Some((handle, forward, coarse)) = pressed else {
            return;
        };
        let Some(to) = gizmo::nudge(self.tool, target, handle, forward, coarse) else {
            return;
        };
        if to != target.local
            && let Some(request) =
                self.gizmo_request(ctx, (target.id, target.faces, target.local), to, true)
        {
            out.push(request);
            let said = gizmo::announcement(self.tool, handle, (forward, coarse, target.faces), &to);
            self.set_announcement(target.id, said);
        }
    }
}
