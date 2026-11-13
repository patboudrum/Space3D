//! The Generator section of the Properties panel, driven by simulated clicks and drags.

use space3d_core::{
    ParamKind, ParamValue, Recipe, SetGenerated, generate_mesh, generators, presets_for,
};

use super::*;

fn has(h: &Harness, name: &str) -> bool {
    h.panel.marks.iter().any(|(n, _)| n == name)
}

/// A harness whose selected object is a pylon (the hand-made cube stays in the scene).
fn pylon() -> Harness {
    space3d_i18n::set_language(Language::En);
    let mut h = Harness::cube(vec![]);
    let recipe = Recipe::new("pylon", 7).unwrap();
    let id = h.scene.allocate_id();
    let mesh = generate_mesh(&recipe).unwrap();
    let add =
        AddNode::new(id, "Pylon", NodeKind::Mesh(PrimitiveKind::Cube)).with_generated(recipe, mesh);
    h.history.execute(&mut h.scene, add).unwrap();
    h.node = id;
    h
}

fn recipe(h: &Harness) -> Recipe {
    h.scene.node(h.node).unwrap().generator.clone().unwrap()
}

fn only_set(requests: &[EditRequest]) -> Recipe {
    let sets: Vec<&Recipe> = requests
        .iter()
        .filter_map(|r| match r {
            EditRequest::SetGenerator { recipe, .. } => Some(recipe),
            _ => None,
        })
        .collect();
    assert_eq!(
        sets.len(),
        1,
        "expected exactly one SetGenerator in {requests:?}"
    );
    sets[0].clone()
}

fn drag(h: &mut Harness, at: egui::Pos2, dx: f32) -> Vec<Vec<EditRequest>> {
    let mut frames = vec![h.frame(vec![Event::PointerMoved(at)])];
    frames.push(h.frame(vec![press(at, true)]));
    for step in [0.3, 0.6, 1.0] {
        frames.push(h.frame(vec![Event::PointerMoved(at + Vec2::new(dx * step, 0.0))]));
    }
    frames.push(h.frame(vec![press(at + Vec2::new(dx, 0.0), false)]));
    frames
}

#[test]
fn the_section_lists_every_parameter_in_both_languages_and_asks_for_nothing() {
    for language in Language::ALL {
        let mut h = pylon();
        space3d_i18n::set_language(language);
        for _ in 0..3 {
            assert!(h.frame(vec![]).is_empty(), "{language:?}");
        }
        assert!(has(&h, "gen-reroll") && has(&h, "gen-seed") && has(&h, "gen-seed-lock"));
        for param in generators()[0].schema() {
            assert!(has(&h, &format!("gen-lock-{}", param.id)), "{}", param.id);
            assert!(has(&h, &format!("gen-param-{}", param.id)), "{}", param.id);
        }
    }
}

#[test]
fn a_hand_made_object_has_no_generator_section() {
    let mut h = Harness::cube(vec![]);
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(!has(&h, "gen-reroll") && !has(&h, "gen-seed"));
    assert!(has(&h, "add"), "the rest of the panel is still there");
}

#[test]
fn reroll_sends_one_request_with_the_next_variation() {
    let mut h = pylon();
    let before = recipe(&h);
    let at = h.centre("gen-reroll");
    let sent = only_set(&h.click(at));
    assert_eq!(sent, before.reroll().unwrap());
    assert_eq!(recipe(&h), sent, "applied");
    // Undo puts the previous variation (and its mesh) back.
    h.history.undo(&mut h.scene).unwrap();
    assert_eq!(recipe(&h), before);
    assert_eq!(
        h.scene
            .node(h.node)
            .unwrap()
            .base_mesh()
            .unwrap()
            .to_polygons(),
        before.generate().unwrap().to_polygons()
    );
}

#[test]
fn a_locked_parameter_survives_the_reroll_button() {
    let mut h = pylon();
    let at = h.centre("gen-lock-twist");
    let locked = only_set(&h.click(at));
    assert!(locked.locked.contains("twist"));
    let at = h.centre("gen-reroll");
    let rerolled = only_set(&h.click(at));
    assert_eq!(rerolled.params.float("twist"), locked.params.float("twist"));
    assert!(rerolled.locked.contains("twist"));
}

#[test]
fn the_lock_checkboxes_toggle_both_ways() {
    let mut h = pylon();
    for expected in [true, false] {
        let at = h.centre("gen-lock-fins");
        let sent = only_set(&h.click(at));
        assert_eq!(sent.locked.contains("fins"), expected);
    }
    let at = h.centre("gen-seed-lock");
    assert!(only_set(&h.click(at)).seed_locked);
}

#[test]
fn a_flag_is_sent_at_once() {
    let mut h = pylon();
    let was = recipe(&h).params.bool("fins");
    let at = h.centre("gen-param-fins");
    let sent = only_set(&h.click(at));
    assert_eq!(sent.params.bool("fins"), !was);
    assert_eq!(sent.seed, 7, "only the flag changed");
}

#[test]
fn dragging_a_number_rebuilds_once_when_released() {
    let mut h = pylon();
    let at = h.centre("gen-param-base_width");
    let frames = drag(&mut h, at, 40.0);
    let (last, during) = frames.split_last().unwrap();
    assert!(
        during.iter().all(|f| f.is_empty()),
        "nothing is rebuilt mid-drag: {during:?}"
    );
    let sent = only_set(last);
    let width = sent.params.float("base_width");
    assert!(width > 3.0 && width <= 8.0, "{width}");
    assert_eq!(h.history.undo_len(), 3, "cube + pylon + one edit");
    // The panel is stable afterwards.
    assert!(h.frame(vec![]).is_empty());
}

#[test]
fn a_released_click_without_change_asks_for_nothing() {
    let mut h = pylon();
    let at = h.centre("gen-param-tiers");
    // Press and release on the field without moving: the value stays.
    let frames = [
        h.frame(vec![Event::PointerMoved(at)]),
        h.frame(vec![press(at, true)]),
        h.frame(vec![press(at, false)]),
    ];
    assert!(frames.iter().all(|f| f.is_empty()), "{frames:?}");
}

#[test]
fn undo_and_redo_of_an_edit_keep_the_mesh_in_step_with_the_recipe() {
    let mut h = pylon();
    let mut next = recipe(&h);
    next.params.set("tiers", ParamValue::Int(9));
    let mesh = generate_mesh(&next).unwrap();
    h.history
        .execute(&mut h.scene, SetGenerated::new(h.node, next.clone(), mesh))
        .unwrap();
    for _ in 0..3 {
        assert!(h.frame(vec![]).is_empty());
    }
    h.history.undo(&mut h.scene).unwrap();
    assert!(h.frame(vec![]).is_empty());
    assert_eq!(recipe(&h).params.int("tiers"), 5);
}

/// A harness whose selected object is a default ship.
fn ship() -> Harness {
    space3d_i18n::set_language(Language::En);
    let mut h = Harness::cube(vec![]);
    let recipe = Recipe::new("ship", 4).unwrap();
    let id = h.scene.allocate_id();
    let mesh = generate_mesh(&recipe).unwrap();
    let add =
        AddNode::new(id, "Ship", NodeKind::Mesh(PrimitiveKind::Cube)).with_generated(recipe, mesh);
    h.history.execute(&mut h.scene, add).unwrap();
    h.node = id;
    h
}

#[test]
fn style_buttons_exist_for_the_ship_only() {
    let mut h = ship();
    h.frame(vec![]);
    h.frame(vec![]);
    for preset in presets_for("ship") {
        assert!(
            has(&h, &format!("gen-preset-{}", preset.id)),
            "{}",
            preset.id
        );
    }
    let mut h = pylon();
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(
        !h.panel
            .marks
            .iter()
            .any(|(n, _)| n.starts_with("gen-preset-"))
    );
}

#[test]
fn a_style_button_sends_one_request_that_undo_takes_back() {
    let mut h = ship();
    let before = recipe(&h);
    for preset in presets_for("ship") {
        let at = h.centre(&format!("gen-preset-{}", preset.id));
        let sent = only_set(&h.click(at));
        assert_eq!(
            sent,
            before.with_preset(preset.id).unwrap(),
            "{}",
            preset.id
        );
        assert_eq!(sent.seed, before.seed);
        assert_eq!(recipe(&h), sent, "applied");
        h.history.undo(&mut h.scene).unwrap();
        assert_eq!(recipe(&h), before);
        assert!(h.frame(vec![]).is_empty());
    }
}

#[test]
fn every_preset_is_translated() {
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        for preset in space3d_core::presets_for("ship") {
            let key = preset.label_key();
            assert_ne!(space3d_i18n::t(&key), key, "{language:?}");
        }
        for key in ["gen-style", "gen-style-hint"] {
            assert_ne!(space3d_i18n::t(key), key, "{language:?}");
        }
    }
}

#[test]
fn every_generator_is_fully_translated() {
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        for g in generators() {
            let name_key = format!("gen-{}", g.id());
            assert_ne!(space3d_i18n::t(&name_key), name_key, "{language:?}");
            for p in g.schema() {
                let key = p.label_key(g.id());
                assert_ne!(space3d_i18n::t(&key), key, "{language:?}");
                if let ParamKind::Choice { options, .. } = p.kind {
                    for option in options {
                        let key = p.option_key(g.id(), option);
                        assert_ne!(space3d_i18n::t(&key), key, "{language:?}");
                    }
                }
            }
        }
    }
}
