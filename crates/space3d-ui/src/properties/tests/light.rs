//! The Light section of the Properties panel, driven by simulated clicks and drags.

use space3d_core::{LightKind, LightParams, SetLight};

use super::*;

/// A harness whose only node is a light of `kind`.
fn light_harness(kind: LightKind) -> Harness {
    space3d_i18n::set_language(Language::En);
    let mut scene = Scene::new();
    let mut history = History::default();
    let node = scene.allocate_id();
    let add = AddNode::new(node, "Lamp", NodeKind::Group).with_light(LightParams::new(kind));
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

fn sets(requests: &[EditRequest]) -> Vec<LightParams> {
    requests
        .iter()
        .filter_map(|r| match r {
            EditRequest::SetLight(_, l) => Some(*l),
            _ => None,
        })
        .collect()
}

fn light_of(h: &Harness) -> LightParams {
    h.scene.node(h.node).unwrap().light.unwrap()
}

#[test]
fn a_light_shows_the_fields_of_its_kind_in_both_languages_and_no_mesh_tools() {
    for (kind, height) in [
        (LightKind::Sun, false),
        (LightKind::Point, false),
        (LightKind::Area, true),
    ] {
        for language in Language::ALL {
            let mut h = light_harness(kind);
            space3d_i18n::set_language(language);
            for _ in 0..3 {
                assert!(h.frame(vec![]).is_empty(), "{kind:?} {language:?}");
            }
            for name in ["light-kind", "light-color", "light-intensity", "light-size"] {
                assert!(has(&h, name), "{kind:?} {language:?}: {name}");
            }
            assert_eq!(has(&h, "light-height"), height, "{kind:?}");
            assert!(!has(&h, "world-header") && !has(&h, "add"), "no mesh tools");
        }
    }
}

#[test]
fn dragging_the_intensity_previews_live_then_records_one_step() {
    let mut h = light_harness(LightKind::Point);
    let at = h.centre("light-intensity");
    let before = light_of(&h);
    let mut frames = vec![h.frame(vec![Event::PointerMoved(at)])];
    frames.push(h.frame(vec![press(at, true)]));
    for step in [20.0, 45.0, 70.0] {
        frames.push(h.frame(vec![Event::PointerMoved(at + Vec2::new(step, 0.0))]));
    }
    assert!(
        frames[2..]
            .iter()
            .any(|f| f.iter().any(|r| matches!(r, EditRequest::PreviewLight(..)))),
        "shown live while the mouse is down"
    );
    assert!(
        frames.iter().all(|f| sets(f).is_empty()),
        "nothing recorded yet"
    );
    frames.push(h.frame(vec![press(at + Vec2::new(70.0, 0.0), false)]));
    frames.push(h.frame(vec![]));
    let recorded: Vec<LightParams> = frames.iter().flat_map(|f| sets(f)).collect();
    assert_eq!(recorded.len(), 1, "one drag, one undo step: {recorded:?}");
    assert!(recorded[0].intensity > before.intensity);
    assert_eq!(
        LightParams {
            intensity: before.intensity,
            ..recorded[0]
        },
        before,
        "only the dragged setting changed"
    );
    h.history.undo(&mut h.scene).unwrap();
    assert_eq!(light_of(&h), before);
}

#[test]
fn releasing_a_field_without_changing_it_sends_nothing() {
    let mut h = light_harness(LightKind::Sun);
    let at = h.centre("light-size");
    let mut all = h.frame(vec![Event::PointerMoved(at)]);
    all.extend(h.frame(vec![press(at, true)]));
    all.extend(h.frame(vec![press(at, false)]));
    all.extend(h.frame(vec![]));
    assert!(
        all.iter()
            .all(|r| !matches!(r, EditRequest::SetLight(..) | EditRequest::PreviewLight(..))),
        "{all:?}"
    );
}

#[test]
fn a_change_made_elsewhere_shows_in_the_fields() {
    let mut h = light_harness(LightKind::Point);
    let area = LightParams::new(LightKind::Area);
    h.history
        .execute(&mut h.scene, SetLight::new(h.node, area))
        .unwrap();
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert!(has(&h, "light-height"), "the area light's height shows");
}

#[test]
fn every_light_text_exists_in_both_languages() {
    use crate::strings::{LightText as T, light, light_kind_name};
    let all = [
        T::Title,
        T::Hint,
        T::Kind,
        T::Color,
        T::Intensity,
        T::IntensityHint,
        T::SunSize,
        T::SunSizeHint,
        T::PointSize,
        T::PointSizeHint,
        T::Width,
        T::Height,
        T::AreaHint,
    ];
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        for text in all {
            let shown = light(text);
            assert!(
                !shown.is_empty() && !shown.starts_with("light-"),
                "{language:?} {text:?}: {shown}"
            );
        }
        for kind in LightKind::ALL {
            assert!(
                !light_kind_name(kind).starts_with("light-"),
                "{language:?} {kind:?}"
            );
        }
        assert!(!crate::strings::menu_lights().starts_with("menu-"));
        for key in ["scene.set_light", "scene.set_lens"] {
            assert_ne!(
                crate::strings::command_label(key),
                crate::strings::command_label("nothing"),
                "{key}"
            );
        }
    }
}
