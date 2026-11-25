//! The accessibility settings through the shell: they reach egui, they are saved, the window
//! draws at every size and contrast.

use egui::{RawInput, TextStyle};

use super::*;
use crate::settings::{Settings, UiMode};
use crate::strings::{AccessText, access};
use crate::theme;
use crate::{Appearance, TEXT_SCALE_RANGE};

fn shell() -> (egui::Context, Shell) {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let ctx = egui::Context::default();
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    (ctx, Shell::new(Layouts::default(), gpu))
}

fn frame(ctx: &egui::Context, shell: &mut Shell) {
    let mut output = ctx.run_ui(RawInput::default(), |ui| shell.show(ui));
    output.textures_delta.clear();
}

fn with(look: Appearance) -> Settings {
    Settings {
        appearance: look,
        ..Settings::default()
    }
}

fn body_size(ctx: &egui::Context) -> f32 {
    ctx.global_style().text_styles[&TextStyle::Body].size
}

#[test]
fn the_text_size_of_the_settings_reaches_egui_and_follows_changes() {
    let (ctx, mut shell) = shell();
    shell.set_settings(with(Appearance {
        text_scale: 1.5,
        high_contrast: false,
        ..Appearance::default()
    }));
    frame(&ctx, &mut shell);
    assert!((body_size(&ctx) - 21.0).abs() < 1e-3);
    shell.set_settings(with(Appearance::default()));
    frame(&ctx, &mut shell);
    assert!((body_size(&ctx) - 14.0).abs() < 1e-3);
}

#[test]
fn high_contrast_reaches_egui_through_the_shell() {
    let (ctx, mut shell) = shell();
    shell.set_settings(with(Appearance {
        high_contrast: true,
        ..Appearance::default()
    }));
    frame(&ctx, &mut shell);
    assert_eq!(
        ctx.global_style().visuals.override_text_color,
        Some(theme::TEXT_HC)
    );
}

#[test]
fn the_light_theme_reaches_egui_through_the_shell_and_back() {
    let (ctx, mut shell) = shell();
    shell.set_settings(with(Appearance {
        light: true,
        ..Appearance::default()
    }));
    frame(&ctx, &mut shell);
    let visuals = ctx.global_style().visuals.clone();
    assert!(!visuals.dark_mode);
    assert_eq!(
        visuals.panel_fill,
        crate::palette::Palette::of(true, false).bg_panel
    );
    shell.set_settings(with(Appearance::default()));
    frame(&ctx, &mut shell);
    assert!(ctx.global_style().visuals.dark_mode);
}

#[test]
fn the_shell_draws_at_every_size_and_contrast_in_both_modes_and_languages() {
    for language in [space3d_i18n::Language::Fr, space3d_i18n::Language::En] {
        for mode in [UiMode::Advanced, UiMode::Easy] {
            for (high_contrast, light) in
                [(false, false), (true, false), (false, true), (true, true)]
            {
                for text_scale in [*TEXT_SCALE_RANGE.start(), 1.0, *TEXT_SCALE_RANGE.end()] {
                    let (ctx, mut shell) = shell();
                    space3d_i18n::set_language(language);
                    shell.set_settings(Settings {
                        ui_mode: mode,
                        onboarded: true,
                        appearance: Appearance {
                            text_scale,
                            high_contrast,
                            light,
                            follow_system: light && high_contrast,
                        },
                        ..Settings::default()
                    });
                    shell.settings_open = true;
                    frame(&ctx, &mut shell);
                    frame(&ctx, &mut shell);
                    assert!(shell.settings_open);
                }
            }
        }
    }
    space3d_i18n::set_language(space3d_i18n::Language::Fr);
}

#[test]
fn the_look_is_saved_and_old_files_keep_the_default_look() {
    let look = Appearance {
        text_scale: 1.25,
        high_contrast: true,
        light: true,
        follow_system: true,
    };
    let saved = with(look).to_json();
    assert_eq!(Settings::from_json(&saved).unwrap().appearance, look);
    let old = Settings::from_json(r#"{"language":"fr"}"#).unwrap();
    assert_eq!(old.appearance, Appearance::default());
    let wild = Settings::from_json(r#"{"appearance":{"text_scale":99.0}}"#).unwrap();
    assert_eq!(wild.appearance.text_scale, *TEXT_SCALE_RANGE.end());
    assert!(!wild.appearance.high_contrast);
    let before = Settings::from_json(r#"{"appearance":{"high_contrast":true}}"#).unwrap();
    assert!(before.appearance.high_contrast && !before.appearance.light);
}

#[test]
fn the_texts_exist_in_both_languages() {
    for text in AccessText::ALL {
        space3d_i18n::set_language(space3d_i18n::Language::Fr);
        let fr = access(text);
        space3d_i18n::set_language(space3d_i18n::Language::En);
        let en = access(text);
        assert!(!fr.is_empty() && fr != text.key(), "{}", text.key());
        assert!(!en.is_empty() && en != text.key(), "{}", text.key());
        assert_ne!(fr, en, "{}", text.key());
    }
    space3d_i18n::set_language(space3d_i18n::Language::Fr);
    assert_eq!(crate::strings::text_size_value(125), "125 %");
    space3d_i18n::set_language(space3d_i18n::Language::En);
    assert_eq!(crate::strings::text_size_value(125), "125%");
    space3d_i18n::set_language(space3d_i18n::Language::Fr);
}

/// The accessibility tree egui hands to the screen reader after a frame.
fn tree(ctx: &egui::Context, shell: &mut Shell) -> Vec<(egui::accesskit::Role, String)> {
    let mut output = ctx.run_ui(RawInput::default(), |ui| shell.show(ui));
    output.textures_delta.clear();
    let update = output
        .platform_output
        .accesskit_update
        .expect("the tree is built once a screen reader asked for it");
    update
        .nodes
        .iter()
        .map(|(_, node)| {
            let name = node.label().or_else(|| node.value()).unwrap_or_default();
            (node.role(), name.to_owned())
        })
        .collect()
}

#[test]
fn a_screen_reader_gets_named_buttons_in_both_modes_and_languages() {
    use egui::accesskit::Role;
    for language in [space3d_i18n::Language::Fr, space3d_i18n::Language::En] {
        for mode in [UiMode::Advanced, UiMode::Easy] {
            let (ctx, mut shell) = shell();
            space3d_i18n::set_language(language);
            shell.set_settings(Settings {
                ui_mode: mode,
                onboarded: true,
                ..Settings::default()
            });
            ctx.enable_accesskit();
            frame_tree_warmup(&ctx, &mut shell);
            let nodes = tree(&ctx, &mut shell);
            let buttons: Vec<_> = nodes.iter().filter(|n| n.0 == Role::Button).collect();
            assert!(
                buttons.len() >= 3,
                "{language:?} {mode:?}: {}",
                buttons.len()
            );
            let unnamed = buttons.iter().filter(|n| n.1.trim().is_empty()).count();
            assert_eq!(unnamed, 0, "{language:?} {mode:?}: buttons without a name");
        }
    }
    space3d_i18n::set_language(space3d_i18n::Language::Fr);
}

#[test]
fn every_control_of_the_real_ui_has_a_name_once_the_tree_is_completed() {
    use egui::accesskit::Role;
    for language in [space3d_i18n::Language::Fr, space3d_i18n::Language::En] {
        let (ctx, mut shell) = shell();
        space3d_i18n::set_language(language);
        shell.set_settings(Settings {
            ui_mode: UiMode::Advanced,
            onboarded: true,
            ..Settings::default()
        });
        ctx.enable_accesskit();
        frame_tree_warmup(&ctx, &mut shell);
        let mut output = ctx.run_ui(RawInput::default(), |ui| shell.show(ui));
        output.textures_delta.clear();
        let mut update = output.platform_output.accesskit_update.expect("a tree");
        let controls = |update: &egui::accesskit::TreeUpdate| {
            update
                .nodes
                .iter()
                .filter(|(_, n)| matches!(n.role(), Role::SpinButton | Role::ComboBox))
                .filter(|(_, n)| n.label().is_none_or(str::is_empty))
                .count()
        };
        assert!(
            controls(&update) > 0,
            "the test needs anonymous controls to mean something"
        );
        crate::name_controls(&mut update, "Space3D");
        assert_eq!(
            controls(&update),
            0,
            "{language:?}: controls without a name"
        );
        let root = update.tree.as_ref().map(|t| t.root).unwrap();
        let (_, window) = update.nodes.iter().find(|(id, _)| *id == root).unwrap();
        assert_eq!(window.label(), Some("Space3D"));
    }
    space3d_i18n::set_language(space3d_i18n::Language::Fr);
}

fn frame_tree_warmup(ctx: &egui::Context, shell: &mut Shell) {
    frame(ctx, shell);
}

#[test]
fn nothing_is_built_for_the_screen_reader_until_it_asks() {
    let (ctx, mut shell) = shell();
    let mut output = ctx.run_ui(RawInput::default(), |ui| shell.show(ui));
    output.textures_delta.clear();
    assert!(output.platform_output.accesskit_update.is_none());
}

#[test]
fn the_windows_expose_named_buttons_too() {
    use crate::commands::Command;
    use egui::accesskit::Role;
    let (ctx, mut shell) = shell();
    space3d_i18n::set_language(space3d_i18n::Language::En);
    // Not onboarded: the welcome window is open as well.
    shell.set_settings(Settings::default());
    shell.run_command(Command::Settings);
    shell.open_template_gallery();
    shell.open_palette();
    ctx.enable_accesskit();
    frame(&ctx, &mut shell);
    let nodes = tree(&ctx, &mut shell);
    let names: Vec<&str> = nodes.iter().map(|n| n.1.as_str()).collect();
    for expected in [
        access(AccessText::HighContrast),
        access(AccessText::Section),
    ] {
        assert!(names.contains(&expected.as_str()), "missing {expected:?}");
    }
    let unnamed = nodes
        .iter()
        .filter(|n| n.0 == Role::Button && n.1.trim().is_empty())
        .count();
    assert_eq!(unnamed, 0, "buttons without a name");
    space3d_i18n::set_language(space3d_i18n::Language::Fr);
}

fn side_fractions(shell: &mut Shell) -> Vec<f32> {
    let ws = shell.layouts.active;
    shell
        .layouts
        .dock_mut(ws)
        .iter_all_nodes()
        .filter_map(|(_, node)| match node {
            egui_dock::Node::Horizontal(s) | egui_dock::Node::Vertical(s) => Some(s.fraction),
            _ => None,
        })
        .collect()
}

#[test]
fn bigger_text_widens_the_side_panels_through_the_shell() {
    let (ctx, mut shell) = shell();
    frame(&ctx, &mut shell);
    let normal = side_fractions(&mut shell);
    shell.set_settings(with(Appearance {
        text_scale: 1.5,
        high_contrast: false,
        ..Appearance::default()
    }));
    frame(&ctx, &mut shell);
    let wide = side_fractions(&mut shell);
    assert_ne!(wide, normal, "the panels must follow the text");
    // Drawing again at the same size does not keep growing them.
    frame(&ctx, &mut shell);
    assert_eq!(side_fractions(&mut shell), wide);
    shell.set_settings(with(Appearance::default()));
    frame(&ctx, &mut shell);
    let back = side_fractions(&mut shell);
    assert!(
        back.iter().zip(&normal).all(|(a, b)| (a - b).abs() < 1e-4),
        "{back:?} vs {normal:?}"
    );
}
