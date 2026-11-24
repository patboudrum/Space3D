//! The keyboard of the 3D view: tool, selection mode, delete and the operators. The keys come
//! from the keymap (the shell hands them over); the palette reaches the same code through
//! [`ViewportPanel::queue`].

use egui::{KeyboardShortcut, Rect, Ui};
use space3d_core::{MeshOp, NodeId, Scene};

use super::{GizmoMode, SelectMode, ViewportContext, ViewportPanel};
use crate::commands::Command;
use crate::keymap::Keymap;
use crate::outliner::EditRequest;

/// The shortcuts of the 3D view, most modifiers first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ViewKeys {
    /// The keymap these were read from.
    source: Keymap,
    list: Vec<(Command, KeyboardShortcut)>,
}

impl Default for ViewKeys {
    fn default() -> Self {
        Self::from_keymap(&Keymap::default())
    }
}

impl ViewKeys {
    /// The 3D view's part of `keymap`.
    pub fn from_keymap(keymap: &Keymap) -> Self {
        Self {
            source: keymap.clone(),
            list: keymap.view_bindings(),
        }
    }
}

/// What a 3D view command does to the view.
enum Action {
    Tool(GizmoMode),
    Mode(SelectMode),
    Operator(MeshOp),
    Delete,
    /// Select the next (`true`) or previous (`false`) object of the hierarchy.
    Step(bool),
}

impl Action {
    fn of(command: Command) -> Option<Action> {
        Some(match command {
            Command::ToolMove => Action::Tool(GizmoMode::Move),
            Command::ToolRotate => Action::Tool(GizmoMode::Rotate),
            Command::ToolScale => Action::Tool(GizmoMode::Scale),
            Command::ModeObject => Action::Mode(SelectMode::Object),
            Command::ModeFace => Action::Mode(SelectMode::Face),
            Command::ModeEdge => Action::Mode(SelectMode::Edge),
            Command::ModeVertex => Action::Mode(SelectMode::Vertex),
            Command::Extrude => Action::Operator(MeshOp::Extrude),
            Command::Inset => Action::Operator(MeshOp::Inset),
            Command::Bevel => Action::Operator(MeshOp::Bevel),
            Command::SelectNext => Action::Step(true),
            Command::SelectPrevious => Action::Step(false),
            Command::DeleteSelection => Action::Delete,
            _ => return None,
        })
    }
}

/// The object after (or before) `current` in the order of the Hierarchy panel. Past the last one
/// nothing is selected, then the first comes again (so the keyboard can also clear the selection).
pub(super) fn step_selection(
    scene: &Scene,
    current: Option<NodeId>,
    forward: bool,
) -> Option<NodeId> {
    let order: Vec<NodeId> = scene.walk().into_iter().map(|(id, _)| id).collect();
    // `None` sits between the last and the first object.
    let at = current.and_then(|c| order.iter().position(|&id| id == c));
    let slots = order.len() + 1;
    let from = at.unwrap_or(order.len());
    let to = if forward {
        (from + 1) % slots
    } else {
        (from + slots - 1) % slots
    };
    order.get(to).copied()
}

impl ViewportPanel {
    /// Makes the view listen to the shortcuts of `keymap` (cheap when nothing changed).
    pub fn set_keys(&mut self, keymap: &Keymap) {
        if self.keys.source != *keymap {
            self.keys = ViewKeys::from_keymap(keymap);
        }
    }

    /// Asks the view to do `command` on its next frame (from the palette). Ignored if it is not
    /// a 3D view command.
    pub fn queue(&mut self, command: Command) {
        if Action::of(command).is_some() {
            self.queued.push(command);
        }
    }

    /// Marks a new shell frame: what was queued while the view was not on screen is dropped,
    /// so that a command from the palette never fires when the user comes back to the view.
    pub(super) fn age_queue(&mut self) {
        self.shown_last = std::mem::take(&mut self.shown_now);
        if !self.shown_last {
            self.queued.clear();
            self.focus_wanted = false;
        }
    }

    /// The gizmo in use (shell tests).
    #[cfg(test)]
    pub fn active_tool(&self) -> GizmoMode {
        self.tool
    }

    /// Whether the view is on screen (the palette only offers its commands then).
    pub fn is_shown(&self) -> bool {
        self.shown_last || self.shown_now
    }

    /// Tool and mode shortcuts (only while the view owns the keyboard: the pointer is over it or
    /// it was reached by Tab, and no other widget has the focus), then what the palette asked for.
    pub(super) fn handle_keys(
        &mut self,
        ui: &Ui,
        response: &egui::Response,
        rect: Rect,
        ctx: &ViewportContext,
        out: &mut Vec<EditRequest>,
    ) {
        let mut commands = std::mem::take(&mut self.queued);
        if self.owns_keyboard(ui, response) {
            for (command, shortcut) in &self.keys.list {
                if ui.input_mut(|i| i.consume_shortcut(shortcut)) {
                    commands.push(*command);
                }
            }
        }
        for command in commands {
            if let Some(action) = Action::of(command) {
                self.run(action, ui, rect, ctx, out);
            }
            if self.modal.is_some() {
                break;
            }
        }
    }

    fn run(
        &mut self,
        action: Action,
        ui: &Ui,
        rect: Rect,
        ctx: &ViewportContext,
        out: &mut Vec<EditRequest>,
    ) {
        match action {
            Action::Tool(tool) => self.tool = tool,
            Action::Mode(mode) => self.set_mode(mode, ctx, out),
            Action::Operator(op) => self.start_modal(op, ui, rect, ctx),
            Action::Step(_) if self.look_only => {}
            Action::Step(forward) => out.push(EditRequest::Select(step_selection(
                ctx.scene,
                ctx.selection,
                forward,
            ))),
            Action::Delete => {
                if let Some(id) = ctx.selection {
                    out.push(EditRequest::Remove(id));
                }
            }
        }
    }
}
