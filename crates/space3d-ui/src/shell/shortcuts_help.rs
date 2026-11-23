//! "Help → Keyboard shortcuts…" (also F1): a read-only list of the shortcuts as they are now.

use egui::{Context, Grid, RichText, ScrollArea, Ui};

use super::Shell;
use super::file_util::dialog_window;
use crate::commands::{Command, Scope};
use crate::strings::{self, KeysText};
use crate::theme;

/// Width of the window's content, in points.
const WIDTH: f32 = 440.0;

impl Shell {
    /// Opens the shortcut list.
    pub fn open_shortcuts(&mut self) {
        self.shortcuts_open = true;
    }

    /// Whether the shortcut list is showing.
    pub fn shortcuts_are_open(&self) -> bool {
        self.shortcuts_open
    }

    /// The commands of `scope` that have a shortcut now, with its text, in registry order.
    pub fn shortcut_rows(&self, scope: Scope) -> Vec<(Command, String)> {
        Command::ALL
            .into_iter()
            .filter(|c| c.scope() == scope)
            .filter_map(|c| Some((c, self.shortcut_text(c)?)))
            .collect()
    }

    fn shortcut_section(&self, ui: &mut Ui, title: KeysText, scope: Scope) {
        ui.add_space(4.0);
        ui.label(RichText::new(strings::keys(title)).strong());
        Grid::new(("shortcut-help", title as u8))
            .num_columns(2)
            .spacing([24.0, 2.0])
            .show(ui, |ui| {
                for (command, text) in self.shortcut_rows(scope) {
                    ui.label(strings::command_name(command));
                    ui.label(RichText::new(text).monospace().color(theme::text_dim()));
                    ui.end_row();
                }
            });
    }

    /// The shortcut list window.
    pub(super) fn shortcuts_window(&mut self, ctx: &Context) {
        if !self.shortcuts_open {
            return;
        }
        let mut open = true;
        dialog_window(&strings::keys(KeysText::HelpTitle))
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_width(WIDTH);
                ui.label(
                    RichText::new(strings::keys(KeysText::HelpIntro)).color(theme::text_dim()),
                );
                ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                    self.shortcut_section(ui, KeysText::HelpGlobal, Scope::Global);
                    self.shortcut_section(ui, KeysText::HelpView, Scope::Viewport);
                });
                ui.add_space(6.0);
                let change = ui
                    .button(strings::keys(KeysText::HelpEdit))
                    .on_hover_text(strings::keys(KeysText::HelpEditHint));
                if change.clicked() {
                    self.settings_open = true;
                    self.shortcuts_open = false;
                }
            });
        if !open {
            self.shortcuts_open = false;
        }
    }
}
