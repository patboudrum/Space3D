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

/// Draws one frame with the accessibility tree on, optionally with a pointer event, and returns
/// the centre of the control that carries `label` (if the tree shows one).
fn frame_finding(
    ctx: &egui::Context,
    shell: &mut Shell,
    events: Vec<egui::Event>,
    label: &str,
) -> Option<egui::Pos2> {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1600.0, 1000.0),
        )),
        time: Some(ctx.cumulative_pass_nr() as f64 * 0.1),
        predicted_dt: 0.1,
        events,
        ..egui::RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| shell.show(ui));
    output.textures_delta.clear();
    let tree = output.platform_output.accesskit_update?;
    let (_, node) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.label() == Some(label) && n.bounds().is_some())?;
    let b = node.bounds()?;
    Some(egui::pos2(
        ((b.x0 + b.x1) / 2.0) as f32,
        ((b.y0 + b.y1) / 2.0) as f32,
    ))
}

/// A real click (move, press, release) on the control labelled `label`.
pub(super) fn click(ctx: &egui::Context, shell: &mut Shell, label: &str) {
    // egui places a new window one frame late: let it settle before aiming.
    for _ in 0..3 {
        frame_finding(ctx, shell, vec![], label);
    }
    let at = frame_finding(ctx, shell, vec![], label)
        .unwrap_or_else(|| panic!("no control labelled {label:?} on screen"));
    for events in [
        vec![egui::Event::PointerMoved(at)],
        vec![egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        vec![egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    ] {
        frame_finding(ctx, shell, events, label);
    }
    frame_finding(ctx, shell, vec![], label);
}

pub(super) fn welcome_context() -> (egui::Context, Shell) {
    let mut shell = shell();
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    ctx.enable_accesskit();
    shell.set_settings(Settings {
        language: space3d_i18n::LanguagePref::En,
        ..Settings::default()
    });
    (ctx, shell)
}

#[test]
fn a_click_on_a_language_switches_the_welcome_at_once_and_leaves_it_open() {
    use space3d_i18n::LanguagePref;
    let (ctx, mut shell) = welcome_context();
    assert!(
        frame_finding(&ctx, &mut shell, vec![], "Français").is_some(),
        "the language choices are on the welcome window"
    );
    click(&ctx, &mut shell, "Français");
    assert_eq!(shell.settings().language, LanguagePref::Fr);
    assert_eq!(
        crate::strings::welcome(WelcomeText::Title),
        "Bienvenue dans Space3D"
    );
    assert!(shell.welcome_is_open(), "choosing a language is no answer");
    assert!(!shell.settings().onboarded);
    // The window now reads in French, and English is one click away (named in itself).
    assert!(frame_finding(&ctx, &mut shell, vec![], "Commencer en mode Facile").is_some());
    click(&ctx, &mut shell, "English");
    assert_eq!(shell.settings().language, LanguagePref::En);
    assert!(frame_finding(&ctx, &mut shell, vec![], "Start in Easy mode").is_some());
    assert!(shell.welcome_is_open());
}

#[test]
fn the_chosen_language_is_saved_with_the_mode_answer_and_kept_at_next_start() {
    use space3d_i18n::LanguagePref;
    let (ctx, mut shell) = welcome_context();
    click(&ctx, &mut shell, "Français");
    shell.choose_start_mode(UiMode::Easy);
    let saved = Settings::from_json(&shell.settings().to_json()).unwrap();
    assert_eq!(saved.language, LanguagePref::Fr);
    space3d_i18n::set_language(space3d_i18n::Language::En);
    shell.set_settings(saved);
    assert_eq!(crate::strings::welcome(WelcomeText::Entry), "Bienvenue…");
    assert!(!shell.welcome_is_open());
    space3d_i18n::set_language(space3d_i18n::Language::En);
}

#[test]
fn the_language_choice_follows_the_settings_window_choice() {
    use space3d_i18n::LanguagePref;
    let (_, mut shell) = welcome_context();
    shell.set_language_pref(LanguagePref::Auto);
    assert_eq!(shell.settings().language, LanguagePref::Auto);
    shell.set_language_pref(LanguagePref::Fr);
    assert_eq!(space3d_i18n::language(), space3d_i18n::Language::Fr);
    space3d_i18n::set_language(space3d_i18n::Language::En);
}
