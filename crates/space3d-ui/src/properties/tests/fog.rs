//! The Fog section of the Properties panel, driven by simulated clicks and drags.

use space3d_core::{FogNoise, FogParams, SetFog};

use super::*;

/// A harness with nothing selected: camera, fog and world are the whole panel.
fn fog_only() -> Harness {
    let mut h = Harness::cube(vec![]);
    h.selected = false;
    h
}

fn has(h: &Harness, name: &str) -> bool {
    h.panel.marks.iter().any(|(n, _)| n == name)
}

fn sets(requests: &[EditRequest]) -> Vec<FogParams> {
    requests
        .iter()
        .filter_map(|r| match r {
            EditRequest::SetFog(f) => Some(*f),
            _ => None,
        })
        .collect()
}

fn set(h: &mut Harness, fog: FogParams) {
    h.history.execute(&mut h.scene, SetFog::new(fog)).unwrap();
    for _ in 0..3 {
        h.frame(vec![]);
    }
}

fn on() -> FogParams {
    FogParams {
        enabled: true,
        ..FogParams::default()
    }
}

#[test]
fn nothing_selected_shows_the_fog_and_asks_for_nothing_in_both_languages() {
    for language in Language::ALL {
        let mut h = fog_only();
        space3d_i18n::set_language(language);
        for _ in 0..3 {
            assert!(h.frame(vec![]).is_empty(), "{language:?}");
        }
        for name in ["fog-enabled", "fog-reset", "lens-focal", "world-seed"] {
            assert!(has(&h, name), "{language:?}: {name}");
        }
    }
}

#[test]
fn a_selected_object_has_a_collapsible_fog_section_too() {
    let mut h = Harness::cube(vec![]);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert!(has(&h, "fog-header"));
}

#[test]
fn the_settings_only_show_when_the_fog_is_on() {
    let mut h = fog_only();
    for name in ["fog-color", "fog-visibility", "fog-height", "fog-glow"] {
        assert!(!has(&h, name), "{name} is meaningless without fog");
    }
    set(&mut h, on());
    for name in [
        "fog-color",
        "fog-visibility",
        "fog-height",
        "fog-base",
        "fog-glow",
        "fog-sky",
        "fog-rays",
    ] {
        assert!(has(&h, name), "{name}");
    }
}

fn cloudy(amount: f32) -> FogParams {
    FogParams {
        noise: FogNoise {
            amount,
            ..FogNoise::default()
        },
        ..on()
    }
}

#[test]
fn the_noise_settings_only_show_when_the_noise_is_on() {
    let noise_only = ["noise-scale", "noise-octaves", "noise-seed"];
    let mut h = fog_only();
    set(&mut h, on());
    assert!(has(&h, "fog-noise"));
    for name in noise_only {
        assert!(!has(&h, &format!("fog-{name}")), "{name} without noise");
    }
    set(&mut h, cloudy(0.5));
    for name in noise_only {
        assert!(has(&h, &format!("fog-{name}")), "{name}");
    }
}

#[test]
fn dragging_the_noise_records_one_step_and_keeps_the_rest() {
    let mut h = fog_only();
    set(&mut h, on());
    let at = h.centre("fog-noise");
    let mut frames = vec![h.frame(vec![Event::PointerMoved(at)])];
    frames.push(h.frame(vec![press(at, true)]));
    for step in [10.0, 25.0, 40.0] {
        frames.push(h.frame(vec![Event::PointerMoved(at + Vec2::new(step, 0.0))]));
    }
    frames.push(h.frame(vec![press(at + Vec2::new(40.0, 0.0), false)]));
    frames.push(h.frame(vec![]));
    let recorded: Vec<FogParams> = frames.iter().flat_map(|f| sets(f)).collect();
    assert_eq!(recorded.len(), 1, "one drag, one undo step: {recorded:?}");
    assert!(recorded[0].noise.amount > 0.0);
    assert_eq!(
        FogParams {
            noise: FogNoise::default(),
            ..recorded[0]
        },
        on(),
        "only the noise changed"
    );
}

#[test]
fn reset_also_clears_the_noise() {
    let mut h = fog_only();
    set(&mut h, cloudy(0.8));
    let at = h.centre("fog-reset");
    assert_eq!(sets(&h.click(at)), vec![FogParams::default()]);
}

#[test]
fn the_checkbox_is_one_undoable_step() {
    let mut h = fog_only();
    let at = h.centre("fog-enabled");
    let sent = h.click(at);
    let recorded = sets(&sent);
    assert_eq!(recorded.len(), 1, "{sent:?}");
    assert!(recorded[0].enabled);
    assert_eq!(
        FogParams {
            enabled: false,
            ..recorded[0]
        },
        FogParams::default()
    );
    assert!(h.scene.fog().enabled);
    h.history.undo(&mut h.scene).unwrap();
    assert!(!h.scene.fog().enabled);
}

#[test]
fn dragging_the_visibility_previews_live_then_records_one_step() {
    let mut h = fog_only();
    set(&mut h, on());
    let at = h.centre("fog-visibility");
    let mut frames = vec![h.frame(vec![Event::PointerMoved(at)])];
    frames.push(h.frame(vec![press(at, true)]));
    for step in [20.0, 45.0, 70.0] {
        frames.push(h.frame(vec![Event::PointerMoved(at + Vec2::new(step, 0.0))]));
    }
    assert!(
        frames[2..]
            .iter()
            .any(|f| f.iter().any(|r| matches!(r, EditRequest::PreviewFog(..)))),
        "shown live while the mouse is down"
    );
    assert!(frames.iter().all(|f| sets(f).is_empty()));
    frames.push(h.frame(vec![press(at + Vec2::new(70.0, 0.0), false)]));
    frames.push(h.frame(vec![]));
    let recorded: Vec<FogParams> = frames.iter().flat_map(|f| sets(f)).collect();
    assert_eq!(recorded.len(), 1, "one drag, one undo step: {recorded:?}");
    assert!(recorded[0].visibility > FogParams::default().visibility);
    assert_eq!(
        FogParams {
            visibility: FogParams::default().visibility,
            ..recorded[0]
        },
        on()
    );
}

#[test]
fn reset_restores_the_default_fog_in_one_step() {
    let mut h = fog_only();
    set(
        &mut h,
        FogParams {
            visibility: 900.0,
            glow: 1.5,
            ..on()
        },
    );
    let at = h.centre("fog-reset");
    let sent = h.click(at);
    assert_eq!(sets(&sent), vec![FogParams::default()], "{sent:?}");
    // Nothing to reset: no step recorded.
    let at = h.centre("fog-reset");
    assert!(sets(&h.click(at)).is_empty());
}

#[test]
fn every_fog_text_exists_in_both_languages() {
    use crate::strings::{FogText as T, fog};
    let all = [
        T::Title,
        T::Hint,
        T::Enabled,
        T::EnabledHint,
        T::Color,
        T::Visibility,
        T::VisibilityHint,
        T::Height,
        T::HeightHint,
        T::Base,
        T::BaseHint,
        T::Glow,
        T::GlowHint,
        T::Sky,
        T::SkyHint,
        T::Rays,
        T::RaysHint,
        T::Noise,
        T::NoiseHint,
        T::NoiseScale,
        T::NoiseScaleHint,
        T::NoiseOctaves,
        T::NoiseOctavesHint,
        T::NoiseSeed,
        T::NoiseSeedHint,
        T::Reset,
    ];
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        for text in all {
            let shown = fog(text);
            assert!(
                !shown.is_empty() && !shown.starts_with("fog-"),
                "{language:?} {text:?}: {shown}"
            );
        }
        let label = crate::strings::command_label("scene.set_fog");
        assert!(!label.contains("cmd-"), "{language:?}: {label}");
    }
}
