//! "Follow the system theme": light or dark comes from the operating system and changes with it.

use egui::{RawInput, Theme};

use super::*;
use crate::Appearance;
use crate::palette::Palette;
use crate::settings::Settings;

/// The look is process-wide: puts the default one back when a test ends, even by a panic, so
/// that the tests running beside this one (gizmo halos, palettes) never see light / contrast.
struct ResetLook(egui::Context);

impl Drop for ResetLook {
    fn drop(&mut self) {
        crate::apply_theme(&self.0);
    }
}

fn shell() -> (egui::Context, Shell) {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    (
        egui::Context::default(),
        Shell::new(Layouts::default(), gpu),
    )
}

/// One frame in which the system says `system` (`None`: it does not say).
fn frame(ctx: &egui::Context, shell: &mut Shell, system: Option<Theme>) {
    let input = RawInput {
        system_theme: system,
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| shell.show(ui));
    output.textures_delta.clear();
}

fn follow(light_fallback: bool) -> Settings {
    Settings {
        appearance: Appearance {
            follow_system: true,
            light: light_fallback,
            ..Appearance::default()
        },
        ..Settings::default()
    }
}

fn is_light(ctx: &egui::Context) -> bool {
    let v = ctx.global_style().visuals.clone();
    let light = Palette::of(true, false);
    if v.panel_fill == light.bg_panel {
        return true;
    }
    assert_eq!(
        v.panel_fill,
        Palette::of(false, false).bg_panel,
        "a Space3D palette"
    );
    false
}

#[test]
fn resolving_takes_the_system_theme_only_when_following_and_when_it_is_known() {
    let stored = |light, follow_system| Appearance {
        light,
        follow_system,
        ..Appearance::default()
    };
    for stored_light in [false, true] {
        // Following: the system wins over the stored choice.
        assert!(
            stored(stored_light, true)
                .resolved(Some(Theme::Light))
                .light
        );
        assert!(!stored(stored_light, true).resolved(Some(Theme::Dark)).light);
        // Following but the system says nothing: the stored choice is the fallback.
        assert_eq!(
            stored(stored_light, true).resolved(None).light,
            stored_light
        );
        // Not following: the system is ignored.
        for system in [None, Some(Theme::Light), Some(Theme::Dark)] {
            assert_eq!(
                stored(stored_light, false).resolved(system).light,
                stored_light
            );
        }
    }
}

#[test]
fn the_shell_follows_the_system_theme_and_its_changes() {
    let (ctx, mut shell) = shell();
    let _reset = ResetLook(ctx.clone());
    shell.set_settings(follow(false));
    frame(&ctx, &mut shell, Some(Theme::Light));
    assert!(is_light(&ctx), "system light");
    frame(&ctx, &mut shell, Some(Theme::Dark));
    assert!(!is_light(&ctx), "the system switched to dark");
    frame(&ctx, &mut shell, Some(Theme::Light));
    assert!(is_light(&ctx), "and back to light");
}

#[test]
fn a_system_that_says_nothing_leaves_the_stored_choice() {
    for stored in [false, true] {
        let (ctx, mut shell) = shell();
        let _reset = ResetLook(ctx.clone());
        shell.set_settings(follow(stored));
        frame(&ctx, &mut shell, None);
        assert_eq!(is_light(&ctx), stored);
    }
}

#[test]
fn without_the_option_the_system_theme_changes_nothing() {
    let (ctx, mut shell) = shell();
    let _reset = ResetLook(ctx.clone());
    shell.set_settings(Settings::default());
    frame(&ctx, &mut shell, Some(Theme::Light));
    assert!(!is_light(&ctx), "the dark look stays dark");
    let light = Settings {
        appearance: Appearance {
            light: true,
            ..Appearance::default()
        },
        ..Settings::default()
    };
    shell.set_settings(light);
    frame(&ctx, &mut shell, Some(Theme::Dark));
    assert!(is_light(&ctx), "the light look stays light");
}

#[test]
fn the_high_contrast_look_follows_the_system_too() {
    let (ctx, mut shell) = shell();
    let _reset = ResetLook(ctx.clone());
    let mut settings = follow(false);
    settings.appearance.high_contrast = true;
    shell.set_settings(settings);
    frame(&ctx, &mut shell, Some(Theme::Light));
    let v = ctx.global_style().visuals.clone();
    assert_eq!(v.panel_fill, Palette::of(true, true).bg_panel);
    assert_eq!(v.override_text_color, Some(Palette::of(true, true).text));
}

#[test]
fn an_old_settings_file_does_not_follow_the_system() {
    let old = r#"{"onboarded": true, "appearance": {"light": true, "high_contrast": false}}"#;
    let settings = Settings::from_json(old).expect("old file");
    assert!(!settings.appearance.follow_system);
    assert!(settings.appearance.light);
    let saved = Settings::from_json(&follow(false).to_json()).expect("round trip");
    assert!(saved.appearance.follow_system);
}
