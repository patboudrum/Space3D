//! Help → Keyboard shortcuts: the list shows the keymap as it is now.

use egui::{Event, Key, KeyboardShortcut, Modifiers, RawInput};

use super::*;
use crate::commands::{Command, Scope};
use crate::settings::Settings;

fn shell() -> (egui::Context, Shell) {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    (ctx, Shell::new(Layouts::default(), gpu))
}

fn frame(ctx: &egui::Context, shell: &mut Shell, events: Vec<Event>) {
    let input = RawInput {
        events,
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| shell.show(ui));
    output.textures_delta.clear();
}

fn f1() -> Event {
    Event::Key {
        key: Key::F1,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn f1_and_the_command_open_the_list_and_it_draws_in_both_languages() {
    let (ctx, mut shell) = shell();
    assert!(!shell.shortcuts_are_open());
    frame(&ctx, &mut shell, vec![f1()]);
    assert!(shell.shortcuts_are_open());
    frame(&ctx, &mut shell, vec![]);
    shell.shortcuts_open = false;
    assert!(shell.run_command(Command::Shortcuts));
    for language in [space3d_i18n::Language::Fr, space3d_i18n::Language::En] {
        space3d_i18n::set_language(language);
        frame(&ctx, &mut shell, vec![]);
        assert!(shell.shortcuts_are_open());
    }
}

#[test]
fn the_rows_follow_the_keymap_and_skip_unbound_commands() {
    let (_, mut shell) = shell();
    let global = shell.shortcut_rows(Scope::Global);
    let view = shell.shortcut_rows(Scope::Viewport);
    assert!(global.contains(&(Command::Undo, "Ctrl+Z".to_owned())));
    assert!(global.contains(&(Command::Shortcuts, "F1".to_owned())));
    assert!(view.contains(&(Command::Extrude, "Shift+E".to_owned())));
    assert!(global.iter().all(|(c, _)| c.scope() == Scope::Global));
    assert!(view.iter().all(|(c, _)| c.scope() == Scope::Viewport));

    let mut settings = Settings::default();
    let g = KeyboardShortcut::new(Modifiers::NONE, Key::G);
    settings.keymap.bind(Command::ToolMove, g).unwrap();
    settings.keymap.unbind(Command::Undo);
    shell.set_settings(settings);
    let global = shell.shortcut_rows(Scope::Global);
    let view = shell.shortcut_rows(Scope::Viewport);
    assert!(view.contains(&(Command::ToolMove, "G".to_owned())));
    assert!(global.iter().all(|(c, _)| *c != Command::Undo));
}

#[test]
fn the_change_button_leads_to_the_settings() {
    let (ctx, mut shell) = super::welcome_tests::welcome_context();
    shell.close_welcome();
    shell.open_shortcuts();
    super::welcome_tests::click(&ctx, &mut shell, "Change…");
    assert!(shell.settings_open);
    assert!(!shell.shortcuts_are_open());
}
