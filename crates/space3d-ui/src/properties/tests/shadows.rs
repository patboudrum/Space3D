//! The Shadows section of the Properties panel, driven by simulated clicks and drags.

use space3d_core::{SetShadows, ShadowParams};

use super::*;

/// A harness with nothing selected: camera, fog, shadows and world are the whole panel.
fn shadows_only() -> Harness {
    let mut h = Harness::cube(vec![]);
    h.selected = false;
    h
}

fn has(h: &Harness, name: &str) -> bool {
    h.panel.marks.iter().any(|(n, _)| n == name)
}

fn sets(requests: &[EditRequest]) -> Vec<ShadowParams> {
    requests
        .iter()
        .filter_map(|r| match r {
            EditRequest::SetShadows(s) => Some(*s),
            _ => None,
        })
        .collect()
}

fn set(h: &mut Harness, shadows: ShadowParams) {
    h.history
        .execute(&mut h.scene, SetShadows::new(shadows))
        .unwrap();
    for _ in 0..3 {
        h.frame(vec![]);
    }
}

fn on() -> ShadowParams {
    ShadowParams {
        enabled: true,
        ..ShadowParams::default()
    }
}

#[test]
fn nothing_selected_shows_the_shadows_and_asks_for_nothing_in_both_languages() {
    for language in Language::ALL {
        let mut h = shadows_only();
        space3d_i18n::set_language(language);
        for _ in 0..3 {
            assert!(h.frame(vec![]).is_empty(), "{language:?}");
        }
        for name in [
            "shadow-enabled",
            "shadow-reset",
            "fog-enabled",
            "lens-focal",
        ] {
            assert!(has(&h, name), "{language:?}: {name}");
        }
    }
}

#[test]
fn a_selected_object_has_a_collapsible_shadows_section_too() {
    let mut h = Harness::cube(vec![]);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert!(has(&h, "shadows-header"));
}

#[test]
fn the_settings_only_show_when_shadows_are_on() {
    let mut h = shadows_only();
    for name in [
        "shadow-resolution",
        "shadow-cascades",
        "shadow-distance",
        "shadow-bias",
    ] {
        assert!(!has(&h, name), "{name} is meaningless without shadows");
    }
    set(&mut h, on());
    for name in [
        "shadow-resolution",
        "shadow-cascades",
        "shadow-distance",
        "shadow-strength",
        "shadow-softness",
        "shadow-bias",
    ] {
        assert!(has(&h, name), "{name}");
    }
}

#[test]
fn the_checkbox_is_one_undoable_step() {
    let mut h = shadows_only();
    let at = h.centre("shadow-enabled");
    let sent = h.click(at);
    let recorded = sets(&sent);
    assert_eq!(recorded.len(), 1, "{sent:?}");
    assert_eq!(recorded[0], on());
    assert!(h.scene.shadows().enabled);
    h.history.undo(&mut h.scene).unwrap();
    assert!(!h.scene.shadows().enabled);
}

#[test]
fn dragging_the_strength_previews_live_then_records_one_step() {
    let mut h = shadows_only();
    set(&mut h, on());
    let at = h.centre("shadow-strength");
    let mut frames = vec![h.frame(vec![Event::PointerMoved(at)])];
    frames.push(h.frame(vec![press(at, true)]));
    for step in [-20.0, -45.0, -70.0] {
        frames.push(h.frame(vec![Event::PointerMoved(at + Vec2::new(step, 0.0))]));
    }
    assert!(
        frames[2..].iter().any(|f| f
            .iter()
            .any(|r| matches!(r, EditRequest::PreviewShadows(..)))),
        "shown live while the mouse is down"
    );
    assert!(frames.iter().all(|f| sets(f).is_empty()));
    frames.push(h.frame(vec![press(at + Vec2::new(-70.0, 0.0), false)]));
    frames.push(h.frame(vec![]));
    let recorded: Vec<ShadowParams> = frames.iter().flat_map(|f| sets(f)).collect();
    assert_eq!(recorded.len(), 1, "one drag, one undo step: {recorded:?}");
    assert!(recorded[0].strength < on().strength);
    assert_eq!(
        ShadowParams {
            strength: on().strength,
            ..recorded[0]
        },
        on()
    );
}

#[test]
fn reset_restores_the_default_shadows_in_one_step() {
    let mut h = shadows_only();
    set(
        &mut h,
        ShadowParams {
            resolution: 4096,
            bias: 3.0,
            ..on()
        },
    );
    let at = h.centre("shadow-reset");
    let sent = h.click(at);
    assert_eq!(sets(&sent), vec![ShadowParams::default()], "{sent:?}");
    // Nothing to reset: no step recorded.
    let at = h.centre("shadow-reset");
    assert!(sets(&h.click(at)).is_empty());
}

#[test]
fn every_shadow_text_exists_in_both_languages() {
    use crate::strings::{ShadowText as T, shadows};
    let all = [
        T::Title,
        T::Hint,
        T::Enabled,
        T::EnabledHint,
        T::Resolution,
        T::ResolutionHint,
        T::Cascades,
        T::CascadesHint,
        T::Distance,
        T::DistanceHint,
        T::Strength,
        T::StrengthHint,
        T::Softness,
        T::SoftnessHint,
        T::Bias,
        T::BiasHint,
        T::Reset,
    ];
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        for text in all {
            let shown = shadows(text);
            assert!(
                !shown.is_empty() && !shown.starts_with("shadow-"),
                "{language:?} {text:?}: {shown}"
            );
        }
        let label = crate::strings::command_label("scene.set_shadows");
        assert!(!label.contains("cmd-"), "{language:?}: {label}");
    }
}
