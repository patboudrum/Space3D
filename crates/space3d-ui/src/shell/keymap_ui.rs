//! The shortcut list of the settings window: click one, press the new keys.

use egui::{Button, CollapsingHeader, Event, Key, KeyboardShortcut, RichText, Ui};

use super::Shell;
use crate::commands::Command;
use crate::keymap::Keymap;
use crate::strings::{self, KeysText};
use crate::theme;

/// What the user pressed while a shortcut was being changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Captured {
    /// Escape: keep the old shortcut.
    Cancel,
    /// Backspace: no shortcut at all.
    Remove,
    /// A combination to bind.
    Keys(KeyboardShortcut),
}

/// The shortcut being changed, and why the last attempt failed.
#[derive(Debug, Default)]
pub(super) struct Rebind {
    /// The command waiting for a key press.
    pub target: Option<Command>,
    /// Message of the last refused shortcut.
    pub notice: Option<String>,
}

impl Rebind {
    /// Applies what was pressed to `keymap`.
    pub fn apply(&mut self, keymap: &mut Keymap, captured: Captured) {
        let Some(command) = self.target else { return };
        match captured {
            Captured::Cancel => {}
            Captured::Remove => keymap.unbind(command),
            Captured::Keys(shortcut) => {
                if let Err(error) = keymap.bind(command, shortcut) {
                    self.notice = Some(strings::bind_error(error));
                    return; // stay in capture so the user can try again
                }
            }
        }
        self.target = None;
        self.notice = None;
    }
}

/// The first key press of this frame, taken out of the input.
fn capture(ui: &Ui) -> Option<Captured> {
    ui.input_mut(|i| {
        let (key, modifiers) = i.events.iter().find_map(|event| match event {
            Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } => Some((*key, *modifiers)),
            _ => None,
        })?;
        i.consume_key(modifiers, key);
        Some(match (key, !modifiers.is_none()) {
            (Key::Escape, false) => Captured::Cancel,
            (Key::Backspace, false) => Captured::Remove,
            _ => Captured::Keys(KeyboardShortcut::new(modifiers, key)),
        })
    })
}

impl Shell {
    /// The "Keyboard shortcuts" section: one row per command.
    pub(super) fn keymap_section(&mut self, ui: &mut Ui, keymap: &mut Keymap) {
        let section = CollapsingHeader::new(strings::keys(KeysText::Section))
            .id_salt("keymap")
            .show(ui, |ui| {
                ui.label(RichText::new(strings::keys(KeysText::Intro)).color(theme::text_dim()));
                if self.rebind.target.is_some()
                    && let Some(captured) = capture(ui)
                {
                    self.rebind.apply(keymap, captured);
                }
                if let Some(notice) = &self.rebind.notice {
                    ui.colored_label(theme::warning(), notice);
                }
                egui::ScrollArea::vertical()
                    .max_height(260.0)
                    .show(ui, |ui| {
                        for command in Command::ALL {
                            self.keymap_row(ui, keymap, command);
                        }
                    });
                if ui.button(strings::keys(KeysText::ResetAll)).clicked() {
                    keymap.reset_all();
                    self.rebind = Default::default();
                }
            });
        section
            .header_response
            .on_hover_text(strings::keys(KeysText::Intro));
    }

    fn keymap_row(&mut self, ui: &mut Ui, keymap: &mut Keymap, command: Command) {
        ui.horizontal(|ui| {
            let waiting = self.rebind.target == Some(command);
            let text = if waiting {
                strings::keys(KeysText::Press)
            } else {
                keymap.shortcut(command).map_or_else(
                    || strings::keys(KeysText::None),
                    |s| strings::shortcut_text(&s),
                )
            };
            let button = Button::new(text)
                .selected(waiting)
                .min_size(egui::vec2(120.0, 0.0));
            if ui.add(button).clicked() {
                self.rebind.target = if waiting { None } else { Some(command) };
                self.rebind.notice = None;
            }
            if keymap.is_customized(command)
                && ui.small_button(strings::keys(KeysText::Reset)).clicked()
            {
                keymap.reset(command);
            }
            ui.label(strings::command_name(command));
        });
    }
}
