//! The Star section of the Properties panel, driven by simulated clicks and drags.

use space3d_core::{SetStar, StarKind, StarParams};

use super::*;

/// A harness whose only node is a star.
fn star_harness() -> Harness {
    space3d_i18n::set_language(Language::En);
    let mut scene = Scene::new();
    let mut history = History::default();
    let node = scene.allocate_id();
    let add = AddNode::new(node, "Star", NodeKind::Mesh(PrimitiveKind::Sphere))
        .with_star(StarParams::new(StarKind::Sun, 5));
    history.execute(&mut scene, add).unwrap();
    Harness {
        egui: egui::Context::default(),
        panel: PropertiesPanel::default(),
        scene,
        history,
        node,
        faces: Vec::new(),
        selected: true,
    }
}

fn has(h: &Harness, name: &str) -> bool {
    h.panel.marks.iter().any(|(n, _)| n == name)
}

fn sets(requests: &[EditRequest]) -> Vec<StarParams> {
    requests
        .iter()
        .filter_map(|r| match r {
            EditRequest::SetStar(_, s) => Some(*s),
            _ => None,
        })
        .collect()
}

fn star_of(h: &Harness) -> StarParams {
    h.scene.node(h.node).unwrap().star.unwrap()
}

fn set(h: &mut Harness, star: StarParams) {
    h.history
        .execute(&mut h.scene, SetStar::new(h.node, star))
        .unwrap();
    for _ in 0..3 {
        h.frame(vec![]);
    }
}

#[test]
fn a_star_shows_its_settings_but_not_the_mesh_tools_in_both_languages() {
    for language in Language::ALL {
        let mut h = star_harness();
        space3d_i18n::set_language(language);
        for _ in 0..3 {
            assert!(h.frame(vec![]).is_empty(), "{language:?}");
        }
        for name in [
            "star-seed",
            "star-reroll",
            "star-temperature",
            "star-intensity",
            "star-granulation",
            "star-corona",
            "star-flare",
            "star-ghosts",
            "star-streaks",
            "star-streak-length",
            "star-halo",
            "star-dispersion",
        ] {
            assert!(has(&h, name), "{language:?}: {name}");
        }
        assert!(!has(&h, "world-header") && !has(&h, "add"), "no mesh tools");
        assert!(!has(&h, "planet-seed"), "not a planet");
    }
}

#[test]
fn flare_settings_hide_when_the_flare_is_off_and_spike_length_without_spikes() {
    let mut h = star_harness();
    let base = star_of(&h);
    set(&mut h, StarParams { flare: 0.0, ..base });
    assert!(has(&h, "star-flare"));
    for name in [
        "star-ghosts",
        "star-streaks",
        "star-halo",
        "star-dispersion",
    ] {
        assert!(!has(&h, name), "{name} is meaningless without a flare");
    }
    set(
        &mut h,
        StarParams {
            flare: 0.5,
            streaks: 0,
            ..base
        },
    );
    assert!(has(&h, "star-ghosts") && !has(&h, "star-streak-length"));
}

#[test]
fn every_text_exists_in_both_languages() {
    use crate::strings::{StarText as T, star, star_kind_name};
    let all = [
        T::Title,
        T::Hint,
        T::Seed,
        T::SeedHint,
        T::Reroll,
        T::RerollHint,
        T::Temperature,
        T::TemperatureHint,
        T::Intensity,
        T::IntensityHint,
        T::Granulation,
        T::GranulationHint,
        T::Corona,
        T::CoronaHint,
        T::FlareTitle,
        T::Flare,
        T::FlareHint,
        T::Ghosts,
        T::GhostsHint,
        T::Streaks,
        T::StreaksHint,
        T::StreakLength,
        T::Halo,
        T::HaloHint,
        T::Dispersion,
        T::DispersionHint,
    ];
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        for text in all {
            let shown = star(text);
            assert!(
                !shown.is_empty() && !shown.starts_with("star-"),
                "{language:?} {text:?}: {shown}"
            );
        }
        for kind in StarKind::ALL {
            assert!(
                !star_kind_name(kind).starts_with("star-"),
                "{language:?} {kind:?}"
            );
        }
        assert!(!crate::strings::menu_stars().starts_with("menu-"));
        assert_ne!(
            crate::strings::command_label("scene.set_star"),
            crate::strings::command_label("nothing")
        );
    }
}

#[test]
fn dragging_the_flare_previews_live_then_records_one_step() {
    let mut h = star_harness();
    let at = h.centre("star-flare");
    let before = star_of(&h);
    let mut frames = vec![h.frame(vec![Event::PointerMoved(at)])];
    frames.push(h.frame(vec![press(at, true)]));
    for step in [20.0, 45.0, 70.0] {
        frames.push(h.frame(vec![Event::PointerMoved(at + Vec2::new(step, 0.0))]));
    }
    assert!(
        frames[2..]
            .iter()
            .any(|f| f.iter().any(|r| matches!(r, EditRequest::PreviewStar(..)))),
        "the edit is shown live while the mouse is down"
    );
    assert!(
        frames.iter().all(|f| sets(f).is_empty()),
        "nothing recorded yet"
    );
    frames.push(h.frame(vec![press(at + Vec2::new(70.0, 0.0), false)]));
    frames.push(h.frame(vec![]));
    let recorded: Vec<StarParams> = frames.iter().flat_map(|f| sets(f)).collect();
    assert_eq!(recorded.len(), 1, "one drag, one undo step: {recorded:?}");
    assert!(recorded[0].flare > before.flare);
    assert_eq!(
        StarParams {
            flare: before.flare,
            ..recorded[0]
        },
        before,
        "only the dragged setting changed"
    );
    h.history.undo(&mut h.scene).unwrap();
    assert_eq!(star_of(&h), before);
}

#[test]
fn re_roll_sends_one_new_seed_and_keeps_the_other_settings() {
    let mut h = star_harness();
    let before = star_of(&h);
    let at = h.centre("star-reroll");
    let requests = h.click(at);
    assert_eq!(sets(&requests), vec![before.reroll()]);
    assert_eq!(star_of(&h), before.reroll());
}
