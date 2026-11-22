//! The user's keyboard shortcuts: the commands whose shortcut differs from the default.
//!
//! Stored in the settings file as `{"save": "Ctrl+Shift+S", "undo": ""}` (an empty text = no
//! shortcut). A file edited by hand can hold anything: [`Keymap::sanitized`] drops what is not a
//! known command or a usable shortcut and unbinds the later one of two commands that share a key.

use std::collections::BTreeMap;

use egui::{Key, KeyboardShortcut, Modifiers};
use serde::{Deserialize, Serialize};

use crate::commands::{Command, Scope};

/// Why a shortcut was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindError {
    /// The shortcut would catch a plain key (typing, viewport tools): it needs Ctrl or Alt.
    NeedsModifier,
    /// Escape, Enter, Backspace and Tab keep their meaning in the 3D view and in dialogs.
    ReservedKey,
    /// Another command already has it.
    Taken(Command),
}

/// Only what counts for a shortcut: Ctrl / Cmd, Alt, Shift.
fn normalized(shortcut: KeyboardShortcut) -> KeyboardShortcut {
    let m = shortcut.modifiers;
    let modifiers = Modifiers {
        alt: m.alt,
        shift: m.shift,
        command: m.command,
        ..Modifiers::NONE
    };
    KeyboardShortcut::new(modifiers, shortcut.logical_key)
}

/// Why `command` cannot have `shortcut`, if it cannot. A global command needs Ctrl or Alt, or a
/// function key (plain letters belong to text fields); a 3D view command may have a plain key,
/// except the ones that steer the operator in progress and the focus.
pub fn check_bindable(command: Command, shortcut: &KeyboardShortcut) -> Result<(), BindError> {
    if command.scope() == Scope::Viewport {
        let reserved = [Key::Escape, Key::Enter, Key::Backspace, Key::Tab];
        return if reserved.contains(&shortcut.logical_key) {
            Err(BindError::ReservedKey)
        } else {
            Ok(())
        };
    }
    let function = shortcut.logical_key.name().starts_with('F')
        && shortcut.logical_key.name()[1..]
            .chars()
            .all(|c| c.is_ascii_digit());
    if shortcut.modifiers.command || shortcut.modifiers.alt || function {
        Ok(())
    } else {
        Err(BindError::NeedsModifier)
    }
}

/// Whether `command` may have `shortcut` (see [`check_bindable`]).
pub fn is_bindable(command: Command, shortcut: &KeyboardShortcut) -> bool {
    check_bindable(command, shortcut).is_ok()
}

/// The text stored in the settings file: `Ctrl+Shift+S`.
pub fn encode(shortcut: &KeyboardShortcut) -> String {
    let m = shortcut.modifiers;
    let mut text = String::new();
    for (on, name) in [(m.command, "Ctrl"), (m.alt, "Alt"), (m.shift, "Shift")] {
        if on {
            text.push_str(name);
            text.push('+');
        }
    }
    text.push_str(shortcut.logical_key.name());
    text
}

/// Reads [`encode`]'s text back (`None` if it is not one).
pub fn decode(text: &str) -> Option<KeyboardShortcut> {
    let mut modifiers = Modifiers::NONE;
    let mut parts = text.split('+').peekable();
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            let key = Key::from_name(part).filter(|k| k.name() == part)?;
            return Some(KeyboardShortcut::new(modifiers, key));
        }
        match part {
            "Ctrl" => modifiers.command = true,
            "Alt" => modifiers.alt = true,
            "Shift" => modifiers.shift = true,
            _ => return None,
        }
    }
    None
}

/// The shortcuts that differ from the defaults.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Keymap(BTreeMap<String, String>);

impl Keymap {
    /// The shortcut of `command` now.
    pub fn shortcut(&self, command: Command) -> Option<KeyboardShortcut> {
        match self.0.get(command.id()) {
            Some(text) => decode(text),
            None => command.default_shortcut(),
        }
    }

    /// Whether `command` has something else than its default shortcut.
    pub fn is_customized(&self, command: Command) -> bool {
        self.0.contains_key(command.id())
    }

    /// The command that owns `shortcut`, other than `except`.
    pub fn owner(&self, shortcut: &KeyboardShortcut, except: Command) -> Option<Command> {
        let wanted = normalized(*shortcut);
        Command::ALL
            .into_iter()
            .filter(|&c| c != except)
            .find(|&c| self.shortcut(c) == Some(wanted))
    }

    /// Gives `command` a new shortcut.
    pub fn bind(&mut self, command: Command, shortcut: KeyboardShortcut) -> Result<(), BindError> {
        let shortcut = normalized(shortcut);
        check_bindable(command, &shortcut)?;
        if let Some(other) = self.owner(&shortcut, command) {
            return Err(BindError::Taken(other));
        }
        self.store(command, Some(shortcut));
        Ok(())
    }

    /// Takes the shortcut of `command` away.
    pub fn unbind(&mut self, command: Command) {
        self.store(command, None);
    }

    /// Gives `command` its default shortcut back, unless another command took it since: then it
    /// has none, so that two commands never share a key.
    pub fn reset(&mut self, command: Command) {
        self.0.remove(command.id());
        if let Some(default) = command.default_shortcut()
            && self.owner(&default, command).is_some()
        {
            self.store(command, None);
        }
    }

    /// Puts every shortcut back to its default.
    pub fn reset_all(&mut self) {
        self.0.clear();
    }

    /// Records `shortcut` for `command`, or nothing at all when it is the default.
    fn store(&mut self, command: Command, shortcut: Option<KeyboardShortcut>) {
        if shortcut == command.default_shortcut() {
            self.0.remove(command.id());
        } else {
            let text = shortcut.map(|s| encode(&s)).unwrap_or_default();
            self.0.insert(command.id().to_owned(), text);
        }
    }

    /// Every bound command, the shortcuts with most modifiers first (egui ignores extra Shift
    /// and Alt, so Ctrl+Shift+S has to be tried before Ctrl+S). Redo also answers to
    /// Ctrl+Shift+Z, unless the user gave those keys to something else.
    pub fn bindings(&self) -> Vec<(Command, KeyboardShortcut)> {
        let mut list: Vec<_> = Command::ALL
            .into_iter()
            .filter_map(|c| Some((c, self.shortcut(c)?)))
            .collect();
        let alias = KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
        if self.owner(&alias, Command::Redo).is_none() {
            list.push((Command::Redo, alias));
        }
        list.sort_by_key(|(_, s)| {
            std::cmp::Reverse(u8::from(s.modifiers.shift) + u8::from(s.modifiers.alt))
        });
        list
    }

    /// The shortcuts the 3D view listens to, most modifiers first.
    pub fn view_bindings(&self) -> Vec<(Command, KeyboardShortcut)> {
        let mut list = self.bindings();
        list.retain(|(c, _)| c.scope() == Scope::Viewport);
        list
    }

    /// The keymap of a settings file read from disk, made safe to use.
    pub fn sanitized(self) -> Keymap {
        let mut clean = Keymap::default();
        for command in Command::ALL {
            let Some(text) = self.0.get(command.id()) else {
                continue;
            };
            match decode(text).map(normalized) {
                Some(s) if is_bindable(command, &s) => clean.store(command, Some(s)),
                None if text.is_empty() => clean.store(command, None),
                _ => {} // unreadable or too loose: the default stays
            }
        }
        // Two commands on one key: the later one loses it.
        let mut taken = Vec::new();
        for command in Command::ALL {
            match clean.shortcut(command) {
                Some(s) if taken.contains(&s) => clean.store(command, None),
                Some(s) => taken.push(s),
                None => {}
            }
        }
        clean
    }
}

#[cfg(test)]
#[path = "keymap_tests.rs"]
mod tests;
