//! The World section of the Properties panel, driven by simulated clicks and drags.

use space3d_core::WorldParams;

use super::*;

/// A harness with nothing selected: the world is the whole panel.
fn world_only() -> Harness {
    let mut h = Harness::cube(vec![]);
    h.selected = false;
    h
}

fn has(h: &Harness, name: &str) -> bool {
    h.panel.marks.iter().any(|(n, _)| n == name)
}

const FIELDS: [&str; 6] = [
    "world-star-density",
    "world-star-brightness",
    "world-nebula-amount",
    "world-nebula-scale",
    "world-nebula-glow",
    "world-light",
];

fn sets(requests: &[EditRequest]) -> Vec<WorldParams> {
    requests
        .iter()
        .filter_map(|r| match r {
            EditRequest::SetWorld(w) => Some(*w),
            _ => None,
        })
        .collect()
}

#[test]
fn nothing_selected_shows_every_world_setting_in_both_languages_and_asks_for_nothing() {
    for language in Language::ALL {
        let mut h = world_only();
        space3d_i18n::set_language(language);
        for _ in 0..3 {
            assert!(h.frame(vec![]).is_empty(), "{language:?}");
        }
        for name in FIELDS {
            assert!(has(&h, name), "{name}");
        }
        for name in [
            "world-seed",
            "world-reroll",
            "world-reset",
            "world-colour-0",
            "world-colour-2",
        ] {
            assert!(has(&h, name), "{name}");
        }
    }
}

#[test]
fn every_text_exists_in_both_languages() {
    use crate::strings::{WorldText as T, world};
    let all = [
        T::Title,
        T::Hint,
        T::Seed,
        T::SeedHint,
        T::Reroll,
        T::RerollHint,
        T::Reset,
        T::ResetHint,
        T::StarDensity,
        T::StarBrightness,
        T::NebulaAmount,
        T::NebulaScale,
        T::NebulaGlow,
        T::Palette,
        T::PaletteHint,
        T::Light,
        T::LightHint,
    ];
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        for text in all {
            let shown = world(text);
            assert!(
                !shown.is_empty() && !shown.starts_with("world-"),
                "{language:?} {text:?}: {shown}"
            );
        }
        assert_ne!(
            crate::strings::command_label("scene.set_world"),
            crate::strings::command_label("nothing")
        );
    }
}

#[test]
fn with_an_object_selected_the_world_is_a_collapsed_section_at_the_end() {
    let mut h = Harness::cube(vec![]);
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(has(&h, "world-header"));
    assert!(!has(&h, "world-reroll"), "folded until opened");
    let at = h.rect("world-header").center();
    h.click(at);
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(has(&h, "world-reroll") && has(&h, "world-star-density"));
}

#[test]
fn dragging_a_number_previews_live_then_records_one_step() {
    let mut h = world_only();
    let at = h.centre("world-nebula-glow");
    let before = *h.scene.world();
    let mut frames = vec![h.frame(vec![Event::PointerMoved(at)])];
    frames.push(h.frame(vec![press(at, true)]));
    for step in [20.0, 45.0, 70.0] {
        frames.push(h.frame(vec![Event::PointerMoved(at + Vec2::new(step, 0.0))]));
    }
    let held = frames.len();
    assert!(
        frames[2..]
            .iter()
            .any(|f| f.iter().any(|r| matches!(r, EditRequest::PreviewWorld(_)))),
        "the edit is shown live while the mouse is down"
    );
    assert!(
        frames.iter().all(|f| sets(f).is_empty()),
        "nothing recorded yet"
    );
    frames.push(h.frame(vec![press(at + Vec2::new(70.0, 0.0), false)]));
    frames.push(h.frame(vec![]));
    assert_eq!(frames.len(), held + 2);
    let recorded: Vec<WorldParams> = frames.iter().flat_map(|f| sets(f)).collect();
    assert_eq!(recorded.len(), 1, "one drag, one undo step: {recorded:?}");
    assert!(recorded[0].nebula_glow > before.nebula_glow);
    assert_eq!(
        WorldParams {
            nebula_glow: before.nebula_glow,
            ..recorded[0]
        },
        before,
        "only the dragged setting changed"
    );
    assert_eq!(h.history.undo_len(), 2, "the cube and the world edit");
    h.history.undo(&mut h.scene).unwrap();
    assert_eq!(*h.scene.world(), before);
}

#[test]
fn re_roll_sends_one_new_seed_and_palette_and_keeps_the_other_settings() {
    let mut h = world_only();
    let before = *h.scene.world();
    let at = h.centre("world-reroll");
    let requests = h.click(at);
    let [after] = sets(&requests)[..] else {
        panic!("expected one SetWorld in {requests:?}");
    };
    assert_eq!(after, before.reroll());
    assert_eq!(*h.scene.world(), after);
}

#[test]
fn reset_restores_the_defaults_and_does_nothing_when_already_default() {
    let mut h = world_only();
    let at = h.centre("world-reset");
    assert!(h.click(at).is_empty(), "already the default world");
    let custom = WorldParams {
        star_density: 0.9,
        seed: 12,
        ..WorldParams::default()
    };
    h.history
        .execute(&mut h.scene, space3d_core::SetWorld::new(custom))
        .unwrap();
    let at = h.centre("world-reset");
    let requests = h.click(at);
    assert_eq!(sets(&requests), vec![WorldParams::default()]);
    assert_eq!(*h.scene.world(), WorldParams::default());
}
