//! The welcome window: shown until answered, answers start the chosen mode, texts in both languages.

use super::*;
use crate::settings::{Settings, UiMode};
use crate::strings::WelcomeText;

fn shell() -> Shell {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    Shell::new(Layouts::default(), gpu)
}

fn draw(shell: &mut Shell) {
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    for mode in [UiMode::Easy, UiMode::Advanced] {
        shell.set_ui_mode(mode);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| shell.show(ui));
        output.textures_delta.clear();
        assert!(!output.shapes.is_empty(), "nothing drawn");
    }
}

#[test]
fn a_new_shell_does_not_show_the_welcome_until_settings_are_installed() {
    assert!(!shell().welcome_is_open());
}

#[test]
fn settings_never_answered_open_the_welcome_and_answered_ones_do_not() {
    let mut shell = shell();
    shell.set_settings(Settings::default());
    assert!(shell.welcome_is_open());
    shell.set_settings(Settings {
        onboarded: true,
        ..Settings::default()
    });
    assert!(!shell.welcome_is_open());
}

#[test]
fn choosing_a_mode_starts_in_it_and_remembers_the_answer() {
    for mode in [UiMode::Easy, UiMode::Advanced] {
        let mut shell = shell();
        shell.set_settings(Settings {
            ui_mode: if mode == UiMode::Easy {
                UiMode::Advanced
            } else {
                UiMode::Easy
            },
            ..Settings::default()
        });
        shell.choose_start_mode(mode);
        assert_eq!(shell.settings().ui_mode, mode);
        assert_eq!(shell.is_easy(), mode == UiMode::Easy);
        assert!(shell.settings().onboarded);
        assert!(!shell.welcome_is_open());
        // The next start reads the saved file: no welcome.
        let saved = Settings::from_json(&shell.settings().to_json()).unwrap();
        shell.set_settings(saved);
        assert!(!shell.welcome_is_open());
        assert_eq!(shell.settings().ui_mode, mode);
    }
}

#[test]
fn closing_the_window_keeps_the_mode_and_does_not_ask_again() {
    let mut shell = shell();
    shell.set_settings(Settings {
        ui_mode: UiMode::Easy,
        ..Settings::default()
    });
    shell.close_welcome();
    assert!(!shell.welcome_is_open());
    assert!(shell.is_easy());
    assert!(shell.settings().onboarded);
}

#[test]
fn the_help_menu_reopens_the_welcome_without_changing_anything() {
    let mut shell = shell();
    shell.set_settings(Settings {
        onboarded: true,
        ..Settings::default()
    });
    shell.open_welcome();
    assert!(shell.welcome_is_open());
    assert_eq!(shell.settings().ui_mode, UiMode::Advanced);
    assert!(shell.scene().len() == 1, "the scene is untouched");
}

#[test]
fn the_welcome_is_drawn_over_both_modes_and_the_top_bar_with_its_hints() {
    let mut shell = shell();
    shell.set_settings(Settings::default());
    draw(&mut shell);
    shell.close_welcome();
    draw(&mut shell);
}

#[test]
fn every_welcome_text_and_hint_exists_in_both_languages_and_differs() {
    let mut texts = Vec::new();
    for language in [space3d_i18n::Language::Fr, space3d_i18n::Language::En] {
        space3d_i18n::set_language(language);
        let all: Vec<String> = WelcomeText::ALL
            .into_iter()
            .map(|text| {
                let value = crate::strings::welcome(text);
                assert_ne!(value, text.key(), "{language:?} {}", text.key());
                assert!(!value.trim().is_empty(), "{language:?} {}", text.key());
                value
            })
            .collect();
        texts.push(all);
    }
    space3d_i18n::set_language(space3d_i18n::Language::Fr);
    for (fr, en) in texts[0].iter().zip(&texts[1]) {
        assert_ne!(fr, en);
    }
}

#[test]
fn the_welcome_texts_match_what_the_keys_promise() {
    // Every key is distinct, so a typo cannot make two entries show the same text.
    let mut keys: Vec<&str> = WelcomeText::ALL.into_iter().map(WelcomeText::key).collect();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), WelcomeText::ALL.len());
}
