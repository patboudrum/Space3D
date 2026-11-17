//! The Planet section of the Properties panel, driven by simulated clicks and drags.

use space3d_core::{PlanetKind, PlanetParams, SetPlanet};

use super::*;

/// A harness whose only node is a planet of `kind`.
fn planet_harness(kind: PlanetKind) -> Harness {
    space3d_i18n::set_language(Language::En);
    let mut scene = Scene::new();
    let mut history = History::default();
    let node = scene.allocate_id();
    let add = AddNode::new(node, "Planet", NodeKind::Mesh(PrimitiveKind::Sphere))
        .with_planet(PlanetParams::new(kind, 5));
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

fn sets(requests: &[EditRequest]) -> Vec<PlanetParams> {
    requests
        .iter()
        .filter_map(|r| match r {
            EditRequest::SetPlanet(_, p) => Some(*p),
            _ => None,
        })
        .collect()
}

fn planet_of(h: &Harness) -> PlanetParams {
    h.scene.node(h.node).unwrap().planet.unwrap()
}

#[test]
fn a_planet_shows_its_settings_but_not_the_mesh_tools_in_both_languages() {
    for language in Language::ALL {
        for kind in PlanetKind::ALL {
            let mut h = planet_harness(kind);
            space3d_i18n::set_language(language);
            for _ in 0..3 {
                assert!(h.frame(vec![]).is_empty(), "{language:?} {kind:?}");
            }
            for name in [
                "planet-seed",
                "planet-reroll",
                "planet-scale",
                "planet-relief",
                "planet-coverage",
                "planet-colour-0",
                "planet-colour-2",
                "planet-atmosphere",
                "planet-atmosphere-colour",
                "planet-ring",
            ] {
                assert!(has(&h, name), "{kind:?}: {name}");
            }
            assert_eq!(
                has(&h, "planet-clouds"),
                matches!(kind, PlanetKind::Terrestrial | PlanetKind::Ice),
                "clouds need a surface and air"
            );
            assert_eq!(
                has(&h, "planet-city-lights"),
                kind == PlanetKind::Terrestrial,
                "cities only on terrestrial planets"
            );
            assert_eq!(
                has(&h, "planet-caps"),
                kind == PlanetKind::Terrestrial,
                "caps only on terrestrial planets"
            );
            assert!(!has(&h, "world-header"), "mesh tools and world are hidden");
            assert!(!has(&h, "add"), "no modifier stack on a planet");
        }
    }
}

#[test]
fn every_text_exists_in_both_languages() {
    use crate::strings::{PlanetText as T, planet, planet_coverage, planet_relief};
    let all = [
        T::Title,
        T::Hint,
        T::Kind,
        T::KindHint,
        T::Seed,
        T::SeedHint,
        T::Reroll,
        T::RerollHint,
        T::Scale,
        T::ScaleHint,
        T::Caps,
        T::CapsHint,
        T::Palette,
        T::Atmosphere,
        T::AtmosphereHint,
        T::AtmosphereColour,
        T::Clouds,
        T::CloudsHint,
        T::CityLights,
        T::CityLightsHint,
        T::Ring,
        T::RingHint,
        T::RingInner,
        T::RingOuter,
        T::RingRadiusHint,
        T::RingColour,
    ];
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        for text in all {
            let shown = planet(text);
            assert!(
                !shown.is_empty() && !shown.starts_with("planet-"),
                "{language:?} {text:?}: {shown}"
            );
        }
        for kind in PlanetKind::ALL {
            for shown in [
                crate::strings::planet_kind_name(kind),
                planet_relief(kind),
                planet_coverage(kind),
                crate::strings::planet_palette_hint(kind),
            ] {
                assert!(
                    !shown.starts_with("planet-"),
                    "{language:?} {kind:?}: {shown}"
                );
            }
        }
        assert!(!crate::strings::menu_planets().starts_with("menu-"));
        assert_ne!(
            crate::strings::command_label("scene.set_planet"),
            crate::strings::command_label("nothing")
        );
    }
}

#[test]
fn dragging_a_number_previews_live_then_records_one_step() {
    let mut h = planet_harness(PlanetKind::Terrestrial);
    let at = h.centre("planet-relief");
    let before = planet_of(&h);
    let mut frames = vec![h.frame(vec![Event::PointerMoved(at)])];
    frames.push(h.frame(vec![press(at, true)]));
    for step in [20.0, 45.0, 70.0] {
        frames.push(h.frame(vec![Event::PointerMoved(at + Vec2::new(step, 0.0))]));
    }
    assert!(
        frames[2..].iter().any(|f| f
            .iter()
            .any(|r| matches!(r, EditRequest::PreviewPlanet(..)))),
        "the edit is shown live while the mouse is down"
    );
    assert!(
        frames.iter().all(|f| sets(f).is_empty()),
        "nothing recorded yet"
    );
    frames.push(h.frame(vec![press(at + Vec2::new(70.0, 0.0), false)]));
    frames.push(h.frame(vec![]));
    let recorded: Vec<PlanetParams> = frames.iter().flat_map(|f| sets(f)).collect();
    assert_eq!(recorded.len(), 1, "one drag, one undo step: {recorded:?}");
    assert!(recorded[0].relief > before.relief);
    assert_eq!(
        PlanetParams {
            relief: before.relief,
            ..recorded[0]
        },
        before,
        "only the dragged setting changed"
    );
    h.history.undo(&mut h.scene).unwrap();
    assert_eq!(planet_of(&h), before);
}

#[test]
fn re_roll_sends_one_new_seed_and_keeps_the_other_settings() {
    let mut h = planet_harness(PlanetKind::Gas);
    let before = planet_of(&h);
    let at = h.centre("planet-reroll");
    let requests = h.click(at);
    assert_eq!(sets(&requests), vec![before.reroll()]);
    assert_eq!(planet_of(&h), before.reroll());
}

#[test]
fn choosing_another_type_keeps_the_seed_and_restores_that_type_s_look() {
    let mut h = planet_harness(PlanetKind::Terrestrial);
    let custom = PlanetParams {
        relief: 0.9,
        ..planet_of(&h)
    };
    h.history
        .execute(&mut h.scene, SetPlanet::new(h.node, custom))
        .unwrap();
    let combo = h.centre("planet-kind");
    h.click(combo);
    h.frame(vec![]);
    h.frame(vec![]);
    let ice = h.rect("planet-kind-ice").center();
    let requests = h.click(ice);
    assert_eq!(
        sets(&requests),
        vec![PlanetParams::new(PlanetKind::Ice, custom.seed)]
    );
    assert_eq!(planet_of(&h).kind, PlanetKind::Ice);
}

#[test]
fn dragging_the_atmosphere_records_one_step_and_undoes() {
    let mut h = planet_harness(PlanetKind::Terrestrial);
    let at = h.centre("planet-atmosphere");
    let before = planet_of(&h);
    let mut frames = vec![h.frame(vec![Event::PointerMoved(at)])];
    frames.push(h.frame(vec![press(at, true)]));
    for step in [20.0, 45.0, 70.0] {
        frames.push(h.frame(vec![Event::PointerMoved(at + Vec2::new(step, 0.0))]));
    }
    frames.push(h.frame(vec![press(at + Vec2::new(70.0, 0.0), false)]));
    frames.push(h.frame(vec![]));
    let recorded: Vec<PlanetParams> = frames.iter().flat_map(|f| sets(f)).collect();
    assert_eq!(recorded.len(), 1, "one drag, one undo step: {recorded:?}");
    assert!(recorded[0].atmosphere > before.atmosphere);
    assert_eq!(
        PlanetParams {
            atmosphere: before.atmosphere,
            ..recorded[0]
        },
        before,
        "only the atmosphere changed"
    );
    h.history.undo(&mut h.scene).unwrap();
    assert_eq!(planet_of(&h), before);
}

#[test]
fn rings_show_their_edges_and_colour_only_once_switched_on() {
    let mut h = planet_harness(PlanetKind::Gas);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert!(has(&h, "planet-ring"));
    assert!(!has(&h, "planet-ring-inner") && !has(&h, "planet-ring-colour"));

    let ringed = PlanetParams {
        ring: 0.8,
        ..planet_of(&h)
    };
    h.history
        .execute(&mut h.scene, SetPlanet::new(h.node, ringed))
        .unwrap();
    for _ in 0..3 {
        h.frame(vec![]);
    }
    for name in [
        "planet-ring-inner",
        "planet-ring-outer",
        "planet-ring-colour",
    ] {
        assert!(has(&h, name), "{name}");
    }
}

#[test]
fn dragging_the_inner_edge_past_the_outer_one_pushes_it_out() {
    let mut h = planet_harness(PlanetKind::Gas);
    let ringed = PlanetParams {
        ring: 0.8,
        ring_inner: 1.5,
        ring_outer: 1.7,
        ..planet_of(&h)
    };
    h.history
        .execute(&mut h.scene, SetPlanet::new(h.node, ringed))
        .unwrap();
    for _ in 0..3 {
        h.frame(vec![]);
    }
    let at = h.centre("planet-ring-inner");
    let mut frames = vec![h.frame(vec![Event::PointerMoved(at)])];
    frames.push(h.frame(vec![press(at, true)]));
    for step in [30.0, 60.0, 90.0] {
        frames.push(h.frame(vec![Event::PointerMoved(at + Vec2::new(step, 0.0))]));
    }
    frames.push(h.frame(vec![press(at + Vec2::new(90.0, 0.0), false)]));
    frames.push(h.frame(vec![]));
    let recorded: Vec<PlanetParams> = frames.iter().flat_map(|f| sets(f)).collect();
    assert_eq!(recorded.len(), 1, "one drag, one undo step: {recorded:?}");
    let ring = recorded[0];
    assert!(ring.ring_inner > 1.5, "the edge moved");
    assert!(ring.validate().is_ok(), "still a valid ring: {ring:?}");
}
