//! Settings, language switching, crash recovery and quit confirmation.

use egui::RawInput;
use space3d_core::{AddNode, History, NodeKind, Scene};

use super::*;
use crate::{GpuSummary, Layouts, workspace::Panel};

fn shell() -> (egui::Context, Shell) {
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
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

fn pref(language: LanguagePref) -> Settings {
    Settings {
        language,
        ..Settings::default()
    }
}

#[test]
fn language_switches_hot_without_touching_the_project() {
    let (ctx, mut shell) = shell();
    shell.set_settings(pref(LanguagePref::Fr));
    assert_eq!(shell.title(), "Sans titre — Space3D");
    assert_eq!(strings::panel_title(Panel::Outliner), "Hiérarchie");

    shell.set_settings(pref(LanguagePref::En));
    frame(&ctx, &mut shell);
    assert_eq!(shell.title(), "Untitled — Space3D");
    assert_eq!(strings::panel_title(Panel::Outliner), "Outliner");
    assert!(
        !shell.has_unsaved_changes(),
        "a language change is not an edit"
    );

    shell.set_settings(pref(LanguagePref::Fr));
    assert_eq!(shell.title(), "Sans titre — Space3D");
    assert_eq!(
        strings::history_hint("Annuler", None, "Ctrl+Z"),
        "Annuler : rien à faire"
    );
}

#[test]
fn settings_window_draws_in_both_languages() {
    let (ctx, mut shell) = shell();
    for language in [LanguagePref::Fr, LanguagePref::En] {
        shell.set_settings(pref(language));
        shell.settings_open = true;
        frame(&ctx, &mut shell);
        assert!(shell.settings_open, "{language:?}");
    }
    assert_eq!(shell.settings().language, LanguagePref::En);
}

#[test]
fn every_translation_key_used_by_the_ui_exists_in_both_languages() {
    let source = include_str!("../strings.rs");
    let mut keys: Vec<&str> = source
        .split('"')
        .skip(1)
        .step_by(2)
        .filter(|s| {
            s.len() > 3 && s.contains('-') && s.chars().all(|c| c.is_ascii_lowercase() || c == '-')
        })
        .filter(|s| !s.starts_with('-') && !s.ends_with('-'))
        .collect();
    keys.extend(["cmd-scene-add-node", "cmd-scene-reparent-node"]);
    assert!(keys.len() > 60, "key scan found only {}", keys.len());
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        for key in &keys {
            assert_ne!(
                &space3d_i18n::t(key),
                key,
                "`{key}` missing in {language:?}"
            );
        }
    }
}

#[test]
fn command_labels_are_translated_with_a_fallback() {
    space3d_i18n::set_language(Language::En);
    assert_eq!(strings::command_label("scene.add_node"), "Add node");
    assert_eq!(
        strings::command_label("scene.reparent_node"),
        "Move in hierarchy"
    );
    assert_eq!(strings::command_label("something.new"), "Scene change");
}

#[test]
fn recovery_restores_as_unsaved_work_or_is_ignored() {
    let mut recovered = Scene::new();
    let id = recovered.allocate_id();
    History::default()
        .execute(
            &mut recovered,
            AddNode::new(id, "Saved by autosave", NodeKind::Group),
        )
        .unwrap();

    let (ctx, mut shell) = shell();
    shell.offer_recovery(recovered.clone());
    assert!(shell.recovery_pending());
    frame(&ctx, &mut shell); // the dialog is drawn, nothing decided yet
    assert!(shell.recovery_pending());
    assert_eq!(shell.scene().len(), 1);

    // Simulate the "Recover" click through the same code path the button uses.
    let scene = shell.recovery.take().unwrap();
    shell.install(scene, None);
    shell.files.mark_dirty();
    assert!(
        shell.has_unsaved_changes(),
        "recovered work is not saved yet"
    );
    assert_eq!(
        shell.scene().node(id).map(|n| n.name.as_str()),
        Some("Saved by autosave")
    );
    assert!(!shell.recovery_pending());
}
