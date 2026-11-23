//! Texts of the command palette and of the shortcut settings.

use egui::KeyboardShortcut;
use space3d_i18n::{t, t_args};

use crate::commands::Command;
use crate::keymap::BindError;

/// A text of the palette or of the shortcut settings in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeysText {
    PaletteTitle,
    PaletteHint,
    PaletteEmpty,
    PaletteButton,
    Section,
    Intro,
    Press,
    None,
    Reset,
    ResetAll,
    NeedsModifier,
    ReservedKey,
    HelpEntry,
    HelpEntryHint,
    HelpTitle,
    HelpIntro,
    HelpGlobal,
    HelpView,
    HelpEdit,
    HelpEditHint,
}

impl KeysText {
    /// Every text, for the tests.
    #[cfg(test)]
    pub const ALL: [KeysText; 20] = [
        KeysText::PaletteTitle,
        KeysText::PaletteHint,
        KeysText::PaletteEmpty,
        KeysText::PaletteButton,
        KeysText::Section,
        KeysText::Intro,
        KeysText::Press,
        KeysText::None,
        KeysText::Reset,
        KeysText::ResetAll,
        KeysText::NeedsModifier,
        KeysText::ReservedKey,
        KeysText::HelpEntry,
        KeysText::HelpEntryHint,
        KeysText::HelpTitle,
        KeysText::HelpIntro,
        KeysText::HelpGlobal,
        KeysText::HelpView,
        KeysText::HelpEdit,
        KeysText::HelpEditHint,
    ];

    /// The message key of this text.
    pub fn key(self) -> &'static str {
        match self {
            KeysText::PaletteTitle => "palette-title",
            KeysText::PaletteHint => "palette-hint",
            KeysText::PaletteEmpty => "palette-empty",
            KeysText::PaletteButton => "palette-button",
            KeysText::Section => "keys-section",
            KeysText::Intro => "keys-intro",
            KeysText::Press => "keys-press",
            KeysText::None => "keys-none",
            KeysText::Reset => "keys-reset",
            KeysText::ResetAll => "keys-reset-all",
            KeysText::NeedsModifier => "keys-needs-modifier",
            KeysText::ReservedKey => "keys-reserved-key",
            KeysText::HelpEntry => "help-shortcuts-entry",
            KeysText::HelpEntryHint => "help-shortcuts-entry-hint",
            KeysText::HelpTitle => "help-shortcuts-title",
            KeysText::HelpIntro => "help-shortcuts-intro",
            KeysText::HelpGlobal => "help-shortcuts-global",
            KeysText::HelpView => "help-shortcuts-view",
            KeysText::HelpEdit => "help-shortcuts-edit",
            KeysText::HelpEditHint => "help-shortcuts-edit-hint",
        }
    }
}

/// The text for `text`.
pub fn keys(text: KeysText) -> String {
    t(text.key())
}

/// The name of a command, as the palette and the shortcut list show it.
pub fn command_name(command: Command) -> String {
    t(&command.label_key())
}

/// `Ctrl+Maj+S`.
pub fn shortcut_text(shortcut: &KeyboardShortcut) -> String {
    let m = shortcut.modifiers;
    let mut text = String::new();
    for (on, name) in [
        (m.command, "Ctrl".to_owned()),
        (m.alt, "Alt".to_owned()),
        (m.shift, t("keys-shift")),
    ] {
        if on {
            text.push_str(&name);
            text.push('+');
        }
    }
    text.push_str(shortcut.logical_key.symbol_or_name());
    text
}

/// Why a shortcut was refused.
pub fn bind_error(error: BindError) -> String {
    match error {
        BindError::NeedsModifier => keys(KeysText::NeedsModifier),
        BindError::ReservedKey => keys(KeysText::ReservedKey),
        BindError::Taken(other) => t_args("keys-taken", &[("command", &command_name(other))]),
    }
}
