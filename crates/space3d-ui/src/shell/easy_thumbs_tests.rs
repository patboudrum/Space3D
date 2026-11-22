//! The thumbnails of the Easy assistant's choices.

use space3d_core::{EasyAmbience, EasyShip, SceneImage};

use super::easy_thumbs::THUMBNAILS;
use super::*;
use crate::settings::UiMode;

fn shell() -> Shell {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    let mut shell = Shell::new(Layouts::default(), gpu);
    shell.set_ui_mode(UiMode::Easy);
    shell
}

fn keys() -> Vec<String> {
    let ships = EasyShip::ALL.map(|s| format!("ship-{}", s.id()));
    let ambiences = EasyAmbience::ALL.map(|a| format!("ambience-{}", a.id()));
    ships.into_iter().chain(ambiences).collect()
}

#[test]
fn every_choice_has_a_thumbnail_that_decodes() {
    let keys = keys();
    for key in &keys {
        let bytes = THUMBNAILS
            .iter()
            .find(|(name, _)| name == key)
            .unwrap_or_else(|| panic!("no thumbnail for {key}"))
            .1;
        let image = SceneImage::from_png(key, bytes).unwrap();
        // 16:9, big enough to be seen and small enough to ship.
        assert_eq!(image.width() * 9, image.height() * 16, "{key}");
        assert!(image.width() >= 160, "{key}");
        assert!(bytes.len() < 150_000, "{key}");
    }
    assert_eq!(THUMBNAILS.len(), keys.len());
}

#[test]
fn the_pictures_of_two_choices_differ() {
    // A copied placeholder would pass the decoding test: no two thumbnails may be the same file.
    for (i, (a, bytes_a)) in THUMBNAILS.iter().enumerate() {
        for (b, bytes_b) in &THUMBNAILS[i + 1..] {
            assert_ne!(bytes_a, bytes_b, "{a} and {b} are the same picture");
        }
    }
}

#[test]
fn the_assistant_uploads_every_thumbnail_and_keeps_drawing_after_a_choice() {
    let mut shell = shell();
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    let frame = |shell: &mut Shell| {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| shell.show(ui));
        output.textures_delta.clear();
        assert!(!output.shapes.is_empty(), "nothing drawn");
    };
    frame(&mut shell);
    assert_eq!(shell.easy_thumbs.textures.len(), THUMBNAILS.len());
    shell.easy_pick_ship(EasyShip::Alien);
    shell.easy_pick_ambience(EasyAmbience::Nebula);
    frame(&mut shell);
    assert_eq!(shell.easy_thumbs.textures.len(), THUMBNAILS.len());
}
