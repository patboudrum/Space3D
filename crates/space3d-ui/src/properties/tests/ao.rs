//! The Ambient occlusion section of the Properties panel, driven by simulated clicks and drags.

use space3d_core::{AoParams, SetAo};

use super::*;

/// A harness with nothing selected: camera, fog, shadows, occlusion and world are the whole panel.
fn ao_only() -> Harness {
    let mut h = Harness::cube(vec![]);
    h.selected = false;
    h
}

fn has(h: &Harness, name: &str) -> bool {
    h.panel.marks.iter().any(|(n, _)| n == name)
}

fn sets(requests: &[EditRequest]) -> Vec<AoParams> {
    requests
        .iter()
        .filter_map(|r| match r {
            EditRequest::SetAo(a) => Some(*a),
            _ => None,
        })
        .collect()
}

fn set(h: &mut Harness, ao: AoParams) {
    h.history.execute(&mut h.scene, SetAo::new(ao)).unwrap();
    for _ in 0..3 {
        h.frame(vec![]);
    }
}

fn on() -> AoParams {
    AoParams {
        enabled: true,
        ..AoParams::default()
    }
}

#[test]
fn nothing_selected_shows_the_occlusion_and_asks_for_nothing_in_both_languages() {
    for language in Language::ALL {
        let mut h = ao_only();
        space3d_i18n::set_language(language);
        for _ in 0..3 {
            assert!(h.frame(vec![]).is_empty(), "{language:?}");
        }
        for name in ["ao-enabled", "ao-reset", "shadow-enabled"] {
            assert!(has(&h, name), "{language:?}: {name}");
        }
    }
}

#[test]
fn a_selected_object_has_a_collapsible_occlusion_section_too() {
    let mut h = Harness::cube(vec![]);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert!(has(&h, "ao-header"));
}

#[test]
fn the_settings_only_show_when_the_occlusion_is_on() {
    let mut h = ao_only();
    for name in ["ao-radius", "ao-intensity", "ao-quality"] {
        assert!(!has(&h, name), "{name} is meaningless without occlusion");
    }
    set(&mut h, on());
    for name in ["ao-radius", "ao-intensity", "ao-quality"] {
        assert!(has(&h, name), "{name}");
    }
}

#[test]
fn the_checkbox_is_one_undoable_step() {
    let mut h = ao_only();
    let at = h.centre("ao-enabled");
    let sent = h.click(at);
    let recorded = sets(&sent);
    assert_eq!(recorded, vec![on()], "{sent:?}");
    assert!(h.scene.ao().enabled);
    h.history.undo(&mut h.scene).unwrap();
    assert!(!h.scene.ao().enabled);
}

#[test]
fn dragging_the_intensity_previews_live_then_records_one_step() {
    let mut h = ao_only();
    set(&mut h, on());
    let at = h.centre("ao-intensity");
    let mut frames = vec![h.frame(vec![Event::PointerMoved(at)])];
    frames.push(h.frame(vec![press(at, true)]));
    for step in [-20.0, -45.0, -70.0] {
        frames.push(h.frame(vec![Event::PointerMoved(at + Vec2::new(step, 0.0))]));
    }
    assert!(
        frames[2..]
            .iter()
            .any(|f| f.iter().any(|r| matches!(r, EditRequest::PreviewAo(..)))),
        "shown live while the mouse is down"
    );
    assert!(frames.iter().all(|f| sets(f).is_empty()));
    frames.push(h.frame(vec![press(at + Vec2::new(-70.0, 0.0), false)]));
    frames.push(h.frame(vec![]));
    let recorded: Vec<AoParams> = frames.iter().flat_map(|f| sets(f)).collect();
    assert_eq!(recorded.len(), 1, "one drag, one undo step: {recorded:?}");
    assert!(recorded[0].intensity < on().intensity);
    assert_eq!(
        AoParams {
            intensity: on().intensity,
            ..recorded[0]
        },
        on()
    );
}

#[test]
fn reset_restores_the_default_occlusion_in_one_step() {
    let mut h = ao_only();
    set(
        &mut h,
        AoParams {
            radius: 4.0,
            quality: 3,
            ..on()
        },
    );
    let at = h.centre("ao-reset");
    let sent = h.click(at);
    assert_eq!(sets(&sent), vec![AoParams::default()], "{sent:?}");
    // Nothing to reset: no step recorded.
    let at = h.centre("ao-reset");
    assert!(sets(&h.click(at)).is_empty());
}

#[test]
fn every_occlusion_text_exists_in_both_languages() {
    use crate::strings::{AoText as T, ao};
    let all = [
        T::Title,
        T::Hint,
        T::Enabled,
        T::EnabledHint,
        T::Radius,
        T::RadiusHint,
        T::Intensity,
        T::IntensityHint,
        T::Quality,
        T::QualityHint,
        T::Reset,
    ];
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        for text in all {
            let shown = ao(text);
            assert!(
                !shown.is_empty() && !shown.starts_with("ao-"),
                "{language:?} {text:?}: {shown}"
            );
        }
        let label = crate::strings::command_label("scene.set_ao");
        assert!(!label.contains("cmd-"), "{language:?}: {label}");
    }
}
