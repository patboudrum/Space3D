//! The palette and the shortcuts through the shell: opening, searching, running, rebinding.

use egui::{Event, Key, KeyboardShortcut, Modifiers, RawInput};
use space3d_core::{NodeKind, PrimitiveKind};

use super::*;
use crate::commands::Command;
use crate::keymap::Keymap;
use crate::settings::{Settings, UiMode};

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

fn press(ctx: &egui::Context, shell: &mut Shell, key: Key, modifiers: Modifiers) {
    let mut input = RawInput::default();
    input.events.push(Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    });
    let mut output = ctx.run_ui(input, |ui| shell.show(ui));
    output.textures_delta.clear();
}

fn idle(ctx: &egui::Context, shell: &mut Shell) {
    let mut output = ctx.run_ui(RawInput::default(), |ui| shell.show(ui));
    output.textures_delta.clear();
}

fn ctrl() -> Modifiers {
    Modifiers {
        ctrl: true,
        command: true,
        ..Modifiers::default()
    }
}

fn add_cube(shell: &mut Shell) {
    shell.apply(EditRequest::Add {
        kind: NodeKind::Mesh(PrimitiveKind::Cube),
        parent: None,
    });
}

#[test]
fn the_palette_opens_with_its_shortcut_and_closes_with_escape_or_the_same_keys() {
    let (ctx, mut shell) = shell();
    assert!(!shell.palette_is_open());
    press(&ctx, &mut shell, Key::K, ctrl());
    assert!(shell.palette_is_open());
    press(&ctx, &mut shell, Key::Escape, Modifiers::NONE);
    assert!(!shell.palette_is_open());
    press(&ctx, &mut shell, Key::K, ctrl());
    press(&ctx, &mut shell, Key::K, ctrl());
    assert!(!shell.palette_is_open());
}

#[test]
fn the_search_lists_the_best_match_first_and_only_what_can_run() {
    let (_, mut shell) = shell();
    let all = shell.palette_matches("");
    assert!(all.contains(&Command::Save));
    assert!(!all.contains(&Command::Undo), "nothing to undo yet");
    assert!(
        all.contains(&Command::DeleteSelection),
        "the cube is selected"
    );
    assert_eq!(shell.palette_matches("save as")[0], Command::SaveAs);
    assert_eq!(shell.palette_matches("render")[0], Command::RenderImage);
    assert!(shell.palette_matches("qqqq").is_empty());
    add_cube(&mut shell);
    assert!(shell.palette_matches("undo").contains(&Command::Undo));
    // Easy mode has no workspaces.
    shell.set_ui_mode(UiMode::Easy);
    assert!(shell.palette_matches("workspace").is_empty());
}

#[test]
fn typing_then_enter_runs_the_first_match() {
    let (ctx, mut shell) = shell();
    shell.open_palette();
    shell.set_palette_query("workspace: comp");
    idle(&ctx, &mut shell);
    press(&ctx, &mut shell, Key::Enter, Modifiers::NONE);
    assert!(!shell.palette_is_open());
    assert_eq!(shell.layouts.active, Workspace::Composite);
}

#[test]
fn arrow_keys_move_the_choice() {
    let (ctx, mut shell) = shell();
    shell.open_palette();
    shell.set_palette_query("workspace");
    idle(&ctx, &mut shell);
    press(&ctx, &mut shell, Key::ArrowDown, Modifiers::NONE);
    press(&ctx, &mut shell, Key::Enter, Modifiers::NONE);
    let second = shell.palette_matches("workspace")[1];
    assert_eq!(second, Command::Workspace(Workspace::Scene));
    assert_eq!(shell.layouts.active, Workspace::Scene);
}

#[test]
fn a_command_that_cannot_run_does_nothing() {
    let (_, mut shell) = shell();
    assert!(!shell.run_command(Command::Undo));
    assert!(!shell.run_command(Command::Redo));
    shell.set_ui_mode(UiMode::Easy);
    assert!(!shell.run_command(Command::Workspace(Workspace::Render)));
    assert!(!shell.run_command(Command::DeleteSelection));
}

#[test]
fn commands_do_what_their_menu_entries_do() {
    let (_, mut shell) = shell();
    add_cube(&mut shell);
    let before = shell.scene().len();
    assert!(shell.run_command(Command::Undo));
    assert_eq!(shell.scene().len(), before - 1);
    assert!(shell.run_command(Command::Redo));
    assert_eq!(shell.scene().len(), before);
    add_cube(&mut shell);
    let before = shell.scene().len();
    assert!(shell.run_command(Command::DeleteSelection));
    assert_eq!(shell.scene().len(), before - 1);
    assert!(shell.run_command(Command::SwitchMode));
    assert!(shell.is_easy());
    assert!(shell.run_command(Command::SwitchMode));
    assert!(!shell.is_easy());
    assert!(shell.run_command(Command::RenderImage));
    assert_eq!(shell.layouts.active, Workspace::Render);
    assert!(shell.take_render_command().is_some());
    assert!(shell.run_command(Command::Settings));
    assert!(shell.settings_open);
    assert!(shell.run_command(Command::Welcome));
    assert!(shell.welcome_is_open());
    assert!(shell.run_command(Command::Palette));
    assert!(shell.palette_is_open());
}

#[test]
fn a_default_shortcut_works_and_the_extra_modifier_does_not_fire_the_shorter_one() {
    let (ctx, mut shell) = shell();
    press(&ctx, &mut shell, Key::Num3, ctrl());
    assert_eq!(shell.layouts.active, Workspace::Render);
    // Ctrl+Shift+Z redoes (second way), it does not undo.
    add_cube(&mut shell);
    shell.undo();
    let after_undo = shell.scene().len();
    let shifted = Modifiers {
        shift: true,
        ..ctrl()
    };
    press(&ctx, &mut shell, Key::Z, shifted);
    assert_eq!(shell.scene().len(), after_undo + 1);
    // F12 renders.
    press(&ctx, &mut shell, Key::F12, Modifiers::NONE);
    assert!(shell.take_render_command().is_some());
}

#[test]
fn a_rebound_shortcut_replaces_the_old_one() {
    let (ctx, mut shell) = shell();
    let mut settings = Settings::default();
    let alt_r = KeyboardShortcut::new(Modifiers::ALT, Key::R);
    settings
        .keymap
        .bind(Command::Workspace(Workspace::Render), alt_r)
        .unwrap();
    shell.set_settings(settings);
    press(&ctx, &mut shell, Key::Num3, ctrl());
    assert_ne!(
        shell.layouts.active,
        Workspace::Render,
        "Ctrl+3 is free now"
    );
    press(&ctx, &mut shell, Key::R, Modifiers::ALT);
    assert_eq!(shell.layouts.active, Workspace::Render);
    assert_eq!(
        shell
            .shortcut_text(Command::Workspace(Workspace::Render))
            .unwrap(),
        "Alt+R"
    );
}

#[test]
fn an_unbound_command_has_no_shortcut_and_no_text() {
    let (ctx, mut shell) = shell();
    let mut settings = Settings::default();
    settings
        .keymap
        .unbind(Command::Workspace(Workspace::Composite));
    shell.set_settings(settings);
    assert_eq!(
        shell.shortcut_text(Command::Workspace(Workspace::Composite)),
        None
    );
    press(&ctx, &mut shell, Key::Num4, ctrl());
    assert_ne!(shell.layouts.active, Workspace::Composite);
}

#[test]
fn shortcuts_wait_while_a_shortcut_is_being_chosen() {
    let (ctx, mut shell) = shell();
    shell.rebind.target = Some(Command::Save);
    press(&ctx, &mut shell, Key::Num2, ctrl());
    assert_ne!(shell.layouts.active, Workspace::Scene);
}

#[test]
fn choosing_a_shortcut_binds_it_or_says_why_not() {
    use super::keymap_ui::Captured;
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let mut rebind = keymap_ui::Rebind {
        target: Some(Command::Open),
        notice: None,
    };
    let mut keymap = Keymap::default();
    // Taken: the notice names the owner and the capture goes on.
    let taken = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
    rebind.apply(&mut keymap, Captured::Keys(taken));
    assert!(rebind.notice.as_deref().unwrap().contains("Save"));
    assert_eq!(rebind.target, Some(Command::Open));
    // Too loose, same.
    let plain = KeyboardShortcut::new(Modifiers::NONE, Key::W);
    rebind.apply(&mut keymap, Captured::Keys(plain));
    assert!(rebind.notice.as_deref().unwrap().contains("Ctrl"));
    assert_eq!(keymap, Keymap::default());
    // Fine.
    let free = KeyboardShortcut::new(Modifiers::COMMAND, Key::J);
    rebind.apply(&mut keymap, Captured::Keys(free));
    assert_eq!(rebind.target, None);
    assert_eq!(rebind.notice, None);
    assert_eq!(keymap.shortcut(Command::Open), Some(free));
    // Escape keeps it, Backspace removes it.
    rebind.target = Some(Command::Open);
    rebind.apply(&mut keymap, Captured::Cancel);
    assert_eq!(keymap.shortcut(Command::Open), Some(free));
    rebind.target = Some(Command::Open);
    rebind.apply(&mut keymap, Captured::Remove);
    assert_eq!(keymap.shortcut(Command::Open), None);
    assert_eq!(rebind.target, None);
}

#[test]
fn the_palette_and_the_shortcut_list_draw_in_both_languages_and_modes() {
    let (ctx, mut shell) = shell();
    shell.set_settings(Settings {
        onboarded: true,
        ..Settings::default()
    });
    for language in [space3d_i18n::Language::Fr, space3d_i18n::Language::En] {
        space3d_i18n::set_language(language);
        for mode in [UiMode::Easy, UiMode::Advanced] {
            shell.set_ui_mode(mode);
            shell.open_palette();
            idle(&ctx, &mut shell);
            shell.set_palette_query("zzz");
            idle(&ctx, &mut shell);
            shell.run_command(Command::Settings);
            idle(&ctx, &mut shell);
        }
    }
}

#[test]
fn texts_exist_in_both_languages() {
    use crate::strings::{KeysText, keys};
    let mut seen = Vec::new();
    for language in [space3d_i18n::Language::Fr, space3d_i18n::Language::En] {
        space3d_i18n::set_language(language);
        for text in KeysText::ALL {
            let value = keys(text);
            assert!(!value.is_empty() && value != text.key(), "{}", text.key());
            seen.push((text, language, value));
        }
    }
    for text in KeysText::ALL {
        let of = |l| &seen.iter().find(|x| x.0 == text && x.1 == l).unwrap().2;
        let (fr, en) = (
            of(space3d_i18n::Language::Fr),
            of(space3d_i18n::Language::En),
        );
        if text != KeysText::None {
            assert_ne!(fr, en, "{}", text.key());
        }
    }
    space3d_i18n::set_language(space3d_i18n::Language::Fr);
    assert!(
        crate::strings::shortcut_text(&KeyboardShortcut::new(
            Modifiers::COMMAND | Modifiers::SHIFT,
            Key::S
        ))
        .contains("Maj")
    );
}

#[test]
fn the_palette_runs_3d_view_commands_only_while_the_view_is_on_screen() {
    let (ctx, mut shell) = shell();
    assert!(
        !shell.command_enabled(Command::ToolRotate),
        "nothing drawn yet"
    );
    idle(&ctx, &mut shell);
    assert!(shell.command_enabled(Command::ToolRotate));
    assert!(shell.run_command(Command::ToolRotate));
    idle(&ctx, &mut shell);
    assert_eq!(
        shell.viewport.active_tool(),
        crate::viewport::GizmoMode::Rotate
    );
    // Operators need something selected; the render workspace has no 3D view.
    assert!(!shell.command_enabled(Command::Bevel) || shell.selection.is_some());
    shell.layouts.active = Workspace::Render;
    idle(&ctx, &mut shell);
    idle(&ctx, &mut shell);
    assert!(!shell.command_enabled(Command::ToolMove));
    assert!(!shell.run_command(Command::ToolMove));
    shell.layouts.active = Workspace::Model;
    idle(&ctx, &mut shell);
    assert_eq!(
        shell.viewport.active_tool(),
        crate::viewport::GizmoMode::Rotate
    );
}

#[test]
fn the_palette_finds_the_3d_view_commands_and_shows_their_keys() {
    let (ctx, mut shell) = shell();
    idle(&ctx, &mut shell);
    let found = shell.palette_matches("3D view: extrude");
    assert_eq!(found.first(), Some(&Command::Extrude));
    assert_eq!(shell.shortcut_text(Command::Extrude).unwrap(), "Shift+E");
    assert_eq!(shell.shortcut_text(Command::ToolMove).unwrap(), "W");
    // A rebound key changes the palette's text too.
    let mut settings = Settings::default();
    let g = KeyboardShortcut::new(Modifiers::NONE, Key::G);
    settings.keymap.bind(Command::ToolMove, g).unwrap();
    shell.set_settings(settings);
    assert_eq!(shell.shortcut_text(Command::ToolMove).unwrap(), "G");
}

#[test]
fn a_plain_view_key_does_nothing_unless_the_pointer_is_over_the_view() {
    let (ctx, mut shell) = shell();
    idle(&ctx, &mut shell);
    press(&ctx, &mut shell, Key::E, Modifiers::NONE);
    press(&ctx, &mut shell, Key::E, Modifiers::NONE);
    assert_eq!(
        shell.viewport.active_tool(),
        crate::viewport::GizmoMode::Move
    );
}
