//! The guided tour: steps, the elements it points at, placement of its card, keys, texts.

use egui::{Event, Key, Modifiers, Pos2, RawInput, Rect, vec2};

use super::tour::{ADVANCED_STEPS, EASY_STEPS, TourTarget, card_position};
use super::*;
use crate::settings::{Settings, UiMode};
use crate::strings::TourText;

fn shell() -> (egui::Context, Shell) {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    let mut shell = Shell::new(Layouts::default(), gpu);
    shell.set_settings(Settings {
        onboarded: true,
        ..Settings::default()
    });
    (ctx, shell)
}

fn frame(ctx: &egui::Context, shell: &mut Shell, key: Option<(Key, Modifiers)>) {
    let mut input = RawInput::default();
    if let Some((key, modifiers)) = key {
        input.events.push(Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        });
    }
    let mut output = ctx.run_ui(input, |ui| shell.show(ui));
    output.textures_delta.clear();
}

#[test]
fn starting_shows_the_first_step_closes_the_welcome_and_remembers_the_answer() {
    let (_ctx, mut shell) = shell();
    shell.set_settings(Settings::default());
    assert!(shell.welcome_is_open());
    assert!(!shell.tour_is_open());
    shell.start_tour();
    assert_eq!(shell.tour_step(), Some(0));
    assert!(!shell.welcome_is_open());
    assert!(shell.settings().onboarded);
}

#[test]
fn the_advanced_tour_goes_to_the_workspace_that_has_its_panels() {
    let (_ctx, mut shell) = shell();
    shell.set_active(Workspace::Render);
    shell.start_tour();
    assert_eq!(shell.layouts().active, Workspace::Model);
}

#[test]
fn next_and_previous_walk_the_steps_and_the_last_next_ends_the_tour() {
    for (mode, count) in [
        (UiMode::Advanced, ADVANCED_STEPS.len()),
        (UiMode::Easy, EASY_STEPS.len()),
    ] {
        let (_ctx, mut shell) = shell();
        shell.set_ui_mode(mode);
        shell.start_tour();
        shell.tour_previous();
        assert_eq!(shell.tour_step(), Some(0), "the first step stays the first");
        for step in 1..count {
            shell.tour_next();
            assert_eq!(shell.tour_step(), Some(step));
        }
        shell.tour_previous();
        assert_eq!(shell.tour_step(), Some(count - 2));
        shell.tour_next();
        shell.tour_next();
        assert!(
            !shell.tour_is_open(),
            "{mode:?}: the last step ends the tour"
        );
    }
}

#[test]
fn every_step_points_at_an_element_that_is_on_screen() {
    for (mode, steps) in [
        (UiMode::Advanced, &ADVANCED_STEPS[..]),
        (UiMode::Easy, &EASY_STEPS[..]),
    ] {
        let (ctx, mut shell) = shell();
        shell.set_ui_mode(mode);
        shell.start_tour();
        frame(&ctx, &mut shell, None);
        let screen = ctx.content_rect();
        for &target in steps {
            let rect = shell.tour.rect(target).unwrap_or_else(|| {
                panic!("{mode:?}: nothing was drawn for {target:?}");
            });
            assert!(
                rect.width() > 4.0 && rect.height() > 4.0,
                "{target:?} {rect:?}"
            );
            assert!(
                screen.expand(1.0).contains_rect(rect),
                "{target:?} {rect:?}"
            );
        }
    }
}

#[test]
fn the_tour_draws_in_every_step_and_workspace_without_a_panel_to_point_at() {
    let (ctx, mut shell) = shell();
    for ws in Workspace::ALL {
        shell.set_active(ws);
        shell.start_tour();
        shell.set_active(ws);
        for _ in 0..ADVANCED_STEPS.len() {
            frame(&ctx, &mut shell, None);
            shell.tour_next();
        }
        assert!(!shell.tour_is_open());
    }
}

#[test]
fn switching_mode_in_the_middle_of_the_tour_never_leaves_a_step_past_the_end() {
    let (ctx, mut shell) = shell();
    shell.start_tour();
    for _ in 0..ADVANCED_STEPS.len() - 1 {
        shell.tour_next();
    }
    shell.set_ui_mode(UiMode::Easy);
    frame(&ctx, &mut shell, None);
    assert!(!shell.tour_is_open());
}

#[test]
fn the_keys_drive_the_tour_and_the_shortcuts_sleep_meanwhile() {
    let (ctx, mut shell) = shell();
    shell.start_tour();
    let none = Modifiers::NONE;
    frame(&ctx, &mut shell, Some((Key::ArrowRight, none)));
    assert_eq!(shell.tour_step(), Some(1));
    frame(&ctx, &mut shell, Some((Key::ArrowLeft, none)));
    assert_eq!(shell.tour_step(), Some(0));
    let ctrl = Modifiers {
        ctrl: true,
        command: true,
        ..Modifiers::default()
    };
    frame(&ctx, &mut shell, Some((Key::K, ctrl)));
    assert!(
        !shell.palette_is_open(),
        "Ctrl+K must not act under the tour"
    );
    frame(&ctx, &mut shell, Some((Key::Escape, none)));
    assert!(!shell.tour_is_open());
    frame(&ctx, &mut shell, Some((Key::K, ctrl)));
    assert!(
        shell.palette_is_open(),
        "the shortcut works again afterwards"
    );
}

#[test]
fn starting_from_the_open_welcome_closes_it_and_leaves_the_scene_alone() {
    let (ctx, mut shell) = shell();
    shell.open_welcome();
    frame(&ctx, &mut shell, None);
    shell.start_tour();
    frame(&ctx, &mut shell, None);
    assert!(shell.tour_is_open() && !shell.welcome_is_open());
    assert_eq!(shell.scene().len(), 1, "the scene is untouched");
}

#[test]
fn the_card_stays_in_the_window_and_off_the_element() {
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0));
    let size = vec2(320.0, 170.0);
    let in_window = screen.shrink(1.0);
    let spots = [
        (20.0, 10.0, 60.0, 24.0),
        (1200.0, 10.0, 60.0, 24.0),
        (600.0, 770.0, 80.0, 24.0),
        (10.0, 300.0, 200.0, 400.0),
        (1000.0, 300.0, 270.0, 300.0),
        (400.0, 300.0, 300.0, 100.0),
    ];
    for (x, y, w, h) in spots {
        let target = Rect::from_min_size(Pos2::new(x, y), vec2(w, h));
        let pos = card_position(Some(target), screen, size);
        let card = Rect::from_min_size(pos, size);
        assert!(in_window.contains_rect(card), "{target:?} -> {card:?}");
        assert!(!card.intersects(target), "{target:?} -> {card:?}");
    }
    // An element that fills the window cannot be avoided: the card is still inside the window.
    let pos = card_position(Some(screen), screen, size);
    assert!(in_window.contains_rect(Rect::from_min_size(pos, size)));
    // No element: centred.
    let pos = card_position(None, screen, size);
    assert_eq!(Rect::from_min_size(pos, size).center(), screen.center());
}

#[test]
fn every_tour_text_exists_in_both_languages_and_differs() {
    let slugs: Vec<&str> = ADVANCED_STEPS
        .iter()
        .chain(&EASY_STEPS)
        .map(|target| target.slug())
        .collect();
    let mut all = Vec::new();
    for language in [space3d_i18n::Language::Fr, space3d_i18n::Language::En] {
        space3d_i18n::set_language(language);
        let mut texts: Vec<(String, String)> = TourText::ALL
            .into_iter()
            .map(|t| (t.key().to_owned(), crate::strings::tour(t)))
            .collect();
        for slug in &slugs {
            let (title, body) = crate::strings::tour_step(slug);
            texts.push((format!("{slug}-title"), title));
            texts.push((format!("{slug}-body"), body));
        }
        texts.push(("progress".into(), crate::strings::tour_progress(2, 7)));
        for (key, value) in &texts {
            assert!(!value.trim().is_empty(), "{language:?} {key}");
            assert!(!value.starts_with("tour-"), "{language:?} {key} is missing");
        }
        all.push(texts);
    }
    space3d_i18n::set_language(space3d_i18n::Language::Fr);
    for (fr, en) in all[0].iter().zip(&all[1]) {
        assert_ne!(fr.1, en.1, "{}", fr.0);
    }
    assert!(
        all[1]
            .last()
            .is_some_and(|(_, text)| text.contains('2') && text.contains('7'))
    );
}

#[test]
fn the_steps_have_distinct_names() {
    let mut slugs: Vec<&str> = ADVANCED_STEPS.iter().map(|t| t.slug()).collect();
    slugs.sort_unstable();
    slugs.dedup();
    assert_eq!(slugs.len(), ADVANCED_STEPS.len());
    assert!(EASY_STEPS.iter().all(|t| *t != TourTarget::FileMenu));
}
