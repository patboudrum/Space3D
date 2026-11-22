//! The keymap: text form, refusals, resets, and what a hand-edited file can do.

use super::*;
use crate::commands::Scope;
use crate::settings::Settings;
use crate::workspace::Workspace;

fn ctrl(key: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::COMMAND, key)
}

#[test]
fn shortcuts_survive_their_text_form() {
    for key in Key::ALL {
        for modifiers in [
            Modifiers::COMMAND,
            Modifiers::COMMAND | Modifiers::SHIFT,
            Modifiers::ALT | Modifiers::SHIFT,
        ] {
            let shortcut = KeyboardShortcut::new(modifiers, *key);
            let text = encode(&shortcut);
            assert_eq!(decode(&text), Some(shortcut), "{text}");
        }
    }
    assert_eq!(encode(&ctrl(Key::S)), "Ctrl+S");
    assert_eq!(
        encode(&KeyboardShortcut::new(
            Modifiers::COMMAND | Modifiers::SHIFT,
            Key::S
        )),
        "Ctrl+Shift+S"
    );
    for bad in ["", "Ctrl+", "+S", "Ctrl+Nope", "Hyper+S", "s", "Ctrl+Ctrl"] {
        assert_eq!(decode(bad), None, "{bad:?}");
    }
}

#[test]
fn a_new_keymap_gives_the_defaults() {
    let keymap = Keymap::default();
    for command in Command::ALL {
        assert_eq!(keymap.shortcut(command), command.default_shortcut());
        assert!(!keymap.is_customized(command));
    }
}

#[test]
fn binding_changes_one_command_and_frees_its_old_keys() {
    let mut keymap = Keymap::default();
    keymap.bind(Command::Save, ctrl(Key::W)).unwrap();
    assert_eq!(keymap.shortcut(Command::Save), Some(ctrl(Key::W)));
    assert!(keymap.is_customized(Command::Save));
    // Ctrl+S is free now.
    keymap.bind(Command::Open, ctrl(Key::S)).unwrap();
    assert_eq!(keymap.shortcut(Command::Open), Some(ctrl(Key::S)));
    assert_eq!(
        keymap.shortcut(Command::New),
        Command::New.default_shortcut()
    );
}

#[test]
fn a_taken_or_loose_shortcut_is_refused_and_changes_nothing() {
    let mut keymap = Keymap::default();
    assert_eq!(
        keymap.bind(Command::Open, ctrl(Key::S)),
        Err(BindError::Taken(Command::Save))
    );
    for plain in [Key::W, Key::Delete, Key::Num1] {
        let shortcut = KeyboardShortcut::new(Modifiers::NONE, plain);
        assert_eq!(
            keymap.bind(Command::Open, shortcut),
            Err(BindError::NeedsModifier)
        );
    }
    let shift = KeyboardShortcut::new(Modifiers::SHIFT, Key::E);
    assert_eq!(
        keymap.bind(Command::Open, shift),
        Err(BindError::NeedsModifier)
    );
    assert_eq!(keymap, Keymap::default());
    // A function key alone is fine.
    let f5 = KeyboardShortcut::new(Modifiers::NONE, Key::F5);
    assert_eq!(keymap.bind(Command::Open, f5), Ok(()));
}

#[test]
fn only_what_differs_from_the_default_is_stored() {
    let mut keymap = Keymap::default();
    keymap.bind(Command::Save, ctrl(Key::W)).unwrap();
    keymap.bind(Command::Save, ctrl(Key::S)).unwrap();
    assert_eq!(keymap, Keymap::default());
    keymap.unbind(Command::Save);
    assert_eq!(keymap.shortcut(Command::Save), None);
    assert!(keymap.is_customized(Command::Save));
    // A command with no default stays at no shortcut.
    keymap.unbind(Command::Welcome);
    assert!(!keymap.is_customized(Command::Welcome));
}

#[test]
fn reset_gives_the_default_back_unless_someone_took_it() {
    let mut keymap = Keymap::default();
    keymap.bind(Command::Save, ctrl(Key::W)).unwrap();
    keymap.reset(Command::Save);
    assert_eq!(keymap, Keymap::default());
    keymap.bind(Command::Save, ctrl(Key::W)).unwrap();
    keymap.bind(Command::Open, ctrl(Key::S)).unwrap();
    keymap.reset(Command::Save);
    assert_eq!(keymap.shortcut(Command::Save), None, "Open has Ctrl+S now");
    keymap.reset_all();
    assert_eq!(keymap, Keymap::default());
}

#[test]
fn the_shortcut_with_more_modifiers_is_tried_first() {
    let list = Keymap::default().bindings();
    let at = |c| list.iter().position(|(x, _)| *x == c).unwrap();
    assert!(at(Command::SaveAs) < at(Command::Save));
    let bound = Command::ALL
        .into_iter()
        .filter(|c| c.default_shortcut().is_some())
        .count();
    assert_eq!(list.len(), bound + 1, "Redo's second shortcut");
    let alias = KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    assert!(list.contains(&(Command::Redo, alias)));
    // Given to another command, it is no longer Redo's.
    let mut keymap = Keymap::default();
    keymap.bind(Command::Save, alias).unwrap();
    assert!(!keymap.bindings().contains(&(Command::Redo, alias)));
    assert!(keymap.bindings().contains(&(Command::Save, alias)));
}

#[test]
fn the_settings_file_keeps_the_keymap_and_old_files_get_the_defaults() {
    let mut settings = Settings::default();
    settings.keymap.bind(Command::Save, ctrl(Key::W)).unwrap();
    settings.keymap.unbind(Command::Undo);
    let json = settings.to_json();
    assert!(json.contains(r#""save": "Ctrl+W""#), "{json}");
    assert!(json.contains(r#""undo": """#), "{json}");
    assert_eq!(Settings::from_json(&json).unwrap(), settings);
    let old = Settings::from_json(r#"{"language":"fr"}"#).unwrap();
    assert_eq!(old.keymap, Keymap::default());
}

#[test]
fn a_hand_edited_file_cannot_break_the_keymap() {
    let json = r#"{"keymap": {
        "save": "Ctrl+S",
        "nope": "Ctrl+Q",
        "open": "gibberish",
        "new": "W",
        "import": "Ctrl+S",
        "export": "Ctrl+Alt+E",
        "export-image": "Ctrl+Alt+E",
        "undo": ""
    }}"#;
    let keymap = Settings::from_json(json).unwrap().keymap;
    // Garbage and plain keys: the default stays.
    assert_eq!(
        keymap.shortcut(Command::Open),
        Command::Open.default_shortcut()
    );
    assert_eq!(
        keymap.shortcut(Command::New),
        Command::New.default_shortcut()
    );
    // Two commands on one key: the earlier one in the list keeps it.
    assert_eq!(keymap.shortcut(Command::Save), Some(ctrl(Key::S)));
    assert_eq!(keymap.shortcut(Command::Import), None);
    assert!(keymap.shortcut(Command::Export).is_some());
    assert_eq!(keymap.shortcut(Command::ExportImage), None);
    assert_eq!(keymap.shortcut(Command::Undo), None);
    // No two commands end up on the same keys.
    let list = keymap.bindings();
    for (i, (_, a)) in list.iter().enumerate() {
        assert!(list[i + 1..].iter().all(|(_, b)| a != b));
    }
}

#[test]
fn a_default_shortcut_taken_by_a_custom_one_is_not_given_twice() {
    // Open is customized onto Save's default while Save keeps it by default: one must give way.
    let json = r#"{"keymap": {"open": "Ctrl+S"}}"#;
    let keymap = Settings::from_json(json).unwrap().keymap;
    assert_eq!(keymap.shortcut(Command::Open), Some(ctrl(Key::S)));
    assert_eq!(keymap.shortcut(Command::Save), None);
    let _ = Workspace::ALL;
}

#[test]
fn a_3d_view_command_may_have_a_plain_key_but_not_a_reserved_one() {
    let mut keymap = Keymap::default();
    let plain = |key| KeyboardShortcut::new(Modifiers::NONE, key);
    assert_eq!(keymap.bind(Command::ToolMove, plain(Key::G)), Ok(()));
    assert_eq!(keymap.shortcut(Command::ToolMove), Some(plain(Key::G)));
    for reserved in [Key::Escape, Key::Enter, Key::Backspace, Key::Tab] {
        assert_eq!(
            keymap.bind(Command::ToolScale, plain(reserved)),
            Err(BindError::ReservedKey)
        );
    }
    // A global command still needs Ctrl / Alt / F-key.
    assert_eq!(
        keymap.bind(Command::Save, plain(Key::H)),
        Err(BindError::NeedsModifier)
    );
    // And the key space is shared: W is Move's no more, but Ctrl+Z stays Undo's.
    assert_eq!(
        keymap.bind(Command::ToolScale, plain(Key::G)),
        Err(BindError::Taken(Command::ToolMove))
    );
    assert_eq!(
        keymap.bind(Command::ToolScale, ctrl(Key::Z)),
        Err(BindError::Taken(Command::Undo))
    );
    assert_eq!(keymap.bind(Command::ToolScale, plain(Key::W)), Ok(()));
}

#[test]
fn the_view_bindings_are_the_defaults_of_the_3d_view_only() {
    let list = Keymap::default().view_bindings();
    assert_eq!(list.len(), 11);
    assert!(list.iter().all(|(c, _)| c.scope() == Scope::Viewport));
    // Shift+E is tried before E.
    let shift_e = list
        .iter()
        .position(|(c, _)| *c == Command::Extrude)
        .unwrap();
    let e = list
        .iter()
        .position(|(c, _)| *c == Command::ToolRotate)
        .unwrap();
    assert!(shift_e < e);
}

#[test]
fn a_hand_edited_file_keeps_plain_view_keys_and_drops_reserved_ones() {
    let keymap: Keymap =
        serde_json::from_str(r#"{"tool-move": "G", "tool-scale": "Escape", "save": "S"}"#).unwrap();
    let keymap = keymap.sanitized();
    assert_eq!(
        keymap.shortcut(Command::ToolMove),
        Some(KeyboardShortcut::new(Modifiers::NONE, Key::G))
    );
    assert_eq!(
        keymap.shortcut(Command::ToolScale),
        Command::ToolScale.default_shortcut()
    );
    assert_eq!(
        keymap.shortcut(Command::Save),
        Command::Save.default_shortcut()
    );
}
