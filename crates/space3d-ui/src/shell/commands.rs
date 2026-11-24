//! Doing a command (palette entry or shortcut) and reading the shortcuts of the keymap.

use super::Shell;
use super::files::{Guarded, PathMode};
use crate::commands::{Command, Scope};
use crate::outliner::EditRequest;
use crate::settings::UiMode;
use crate::strings;
use crate::viewport::PerfReport;
use crate::workspace::Workspace;

impl Shell {
    /// Whether `command` makes sense now (the palette lists only those).
    pub fn command_enabled(&self, command: Command) -> bool {
        match command {
            Command::Undo => self.history.undo_len() > 0,
            Command::Redo => self.history.redo_len() > 0,
            Command::DeleteSelection => self.selection.is_some() && !self.is_easy(),
            Command::Extrude | Command::Inset | Command::Bevel => {
                self.selection.is_some() && !self.is_easy() && self.viewport.is_shown()
            }
            Command::FocusViewport => self.viewport.is_shown(),
            Command::SelectNext | Command::SelectPrevious => {
                !self.is_easy() && self.viewport.is_shown()
            }
            c if c.scope() == Scope::Viewport => self.viewport.is_shown(),
            Command::Workspace(_) | Command::ResetLayout => !self.is_easy(),
            _ => true,
        }
    }

    /// Does `command` if it is enabled; `false` if it was not.
    pub fn run_command(&mut self, command: Command) -> bool {
        if !self.command_enabled(command) {
            return false;
        }
        match command {
            Command::Undo => self.undo(),
            Command::Redo => self.redo(),
            Command::New => self.begin(Guarded::New),
            Command::Open => self.begin(Guarded::Open),
            Command::Save => self.save(),
            Command::SaveAs => self.open_path_dialog(PathMode::SaveAs),
            Command::Import => self.open_path_dialog(PathMode::Import),
            Command::Export => self.open_path_dialog(PathMode::Export),
            Command::ExportImage => self.open_image_dialog(),
            Command::Templates => self.open_template_gallery(),
            Command::RenderImage if self.is_easy() => self.easy_render(),
            Command::RenderImage => {
                self.layouts.active = Workspace::Render;
                self.request_render();
            }
            Command::DeleteSelection => {
                if let Some(id) = self.selection {
                    self.apply(EditRequest::Remove(id));
                }
            }
            Command::SwitchMode => self.set_ui_mode(if self.is_easy() {
                UiMode::Advanced
            } else {
                UiMode::Easy
            }),
            Command::ResetLayout => self.layouts.reset(self.layouts.active),
            Command::Workspace(ws) => self.layouts.active = ws,
            Command::Settings => self.settings_open = true,
            Command::Welcome => self.open_welcome(),
            Command::Palette => self.open_palette(),
            Command::Shortcuts => self.open_shortcuts(),
            Command::FocusViewport => self.viewport.request_focus(),
            Command::ToolMove
            | Command::ToolRotate
            | Command::ToolScale
            | Command::ModeObject
            | Command::ModeFace
            | Command::ModeEdge
            | Command::ModeVertex
            | Command::SelectNext
            | Command::SelectPrevious
            | Command::Extrude
            | Command::Inset
            | Command::Bevel => self.viewport.queue(command),
            Command::Performance => {
                self.settings.show_perf = !self.settings.show_perf;
                if !self.settings.show_perf {
                    self.viewport.set_perf(None);
                }
            }
        }
        true
    }

    /// Whether the performance overlay is on (the application then reads the renderer's
    /// numbers each frame and hands them to [`Self::set_perf`]).
    pub fn wants_perf(&self) -> bool {
        self.settings.show_perf
    }

    /// The numbers of the frame just rendered, for the overlay.
    pub fn set_perf(&mut self, report: PerfReport) {
        self.viewport
            .set_perf(self.settings.show_perf.then_some(report));
    }

    /// The shortcut of `command` as text (`None` if it has none).
    pub fn shortcut_text(&self, command: Command) -> Option<String> {
        let shortcut = self.settings.keymap.shortcut(command)?;
        Some(strings::shortcut_text(&shortcut))
    }

    /// Does the commands whose shortcut was pressed. Called once per frame, before the panels
    /// are drawn, while nothing modal has the keyboard.
    pub(super) fn handle_shortcuts(&mut self, ui: &egui::Ui) {
        if self.dialog_has_keyboard() || self.rebind.target.is_some() || self.palette.open {
            return;
        }
        // A focused text field keeps Ctrl+Z and the like (e.g. renaming a node).
        let typing = ui.ctx().egui_wants_keyboard_input();
        for (command, shortcut) in self.settings.keymap.bindings() {
            // The 3D view listens to its own keys (only while the pointer is over it).
            if command.scope() == Scope::Viewport {
                continue;
            }
            if typing && !command.works_in_text_field() {
                continue;
            }
            if ui.input_mut(|i| i.consume_shortcut(&shortcut)) {
                self.run_command(command);
            }
        }
    }
}
