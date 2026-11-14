//! The Post-processing section of the Properties panel, driven by simulated clicks and drags.

use space3d_core::{PostParams, SetPost};

use super::*;

/// A harness with nothing selected: the post-processing is part of the whole panel.
fn post_only() -> Harness {
    let mut h = Harness::cube(vec![]);
    h.selected = false;
    h
}

fn has(h: &Harness, name: &str) -> bool {
    h.panel.marks.iter().any(|(n, _)| n == name)
}

fn sets(requests: &[EditRequest]) -> Vec<PostParams> {
    requests
        .iter()
        .filter_map(|r| match r {
            EditRequest::SetPost(p) => Some(*p),
            _ => None,
        })
        .collect()
}

fn set(h: &mut Harness, post: PostParams) {
    h.history.execute(&mut h.scene, SetPost::new(post)).unwrap();
    for _ in 0..3 {
        h.frame(vec![]);
    }
}

fn bloom() -> PostParams {
    PostParams {
        bloom: true,
        ..PostParams::default()
    }
}

#[test]
fn nothing_selected_shows_the_post_processing_and_asks_for_nothing_in_both_languages() {
    for language in Language::ALL {
        let mut h = post_only();
        space3d_i18n::set_language(language);
        for _ in 0..3 {
            assert!(h.frame(vec![]).is_empty(), "{language:?}");
        }
        for name in ["post-bloom", "post-taa", "post-reset"] {
            assert!(has(&h, name), "{language:?}: {name}");
        }
    }
}

#[test]
fn a_selected_object_has_a_collapsible_post_processing_section_too() {
    let mut h = Harness::cube(vec![]);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert!(has(&h, "post-header"));
}

#[test]
fn the_settings_only_show_when_their_effect_is_on() {
    let mut h = post_only();
    for name in [
        "post-threshold",
        "post-intensity",
        "post-radius",
        "post-feedback",
    ] {
        assert!(
            !has(&h, name),
            "{name} is meaningless with both effects off"
        );
    }
    set(&mut h, bloom());
    for name in ["post-threshold", "post-intensity", "post-radius"] {
        assert!(has(&h, name), "{name}");
    }
    assert!(!has(&h, "post-feedback"), "no history without TAA");
    set(
        &mut h,
        PostParams {
            taa: true,
            ..bloom()
        },
    );
    assert!(has(&h, "post-feedback"));
}

#[test]
fn each_checkbox_is_one_undoable_step() {
    let mut h = post_only();
    let at = h.centre("post-bloom");
    let recorded = sets(&h.click(at));
    assert_eq!(recorded, vec![bloom()]);
    assert!(h.scene.post().bloom);
    h.history.undo(&mut h.scene).unwrap();
    assert!(!h.scene.post().bloom);
    let at = h.centre("post-taa");
    let recorded = sets(&h.click(at));
    assert_eq!(recorded.len(), 1);
    assert!(recorded[0].taa && !recorded[0].bloom);
}

#[test]
fn dragging_the_intensity_previews_live_then_records_one_step() {
    let mut h = post_only();
    set(&mut h, bloom());
    let at = h.centre("post-intensity");
    let mut frames = vec![h.frame(vec![Event::PointerMoved(at)])];
    frames.push(h.frame(vec![press(at, true)]));
    for step in [20.0, 45.0, 70.0] {
        frames.push(h.frame(vec![Event::PointerMoved(at + Vec2::new(step, 0.0))]));
    }
    assert!(
        frames[2..]
            .iter()
            .any(|f| f.iter().any(|r| matches!(r, EditRequest::PreviewPost(..)))),
        "shown live while the mouse is down"
    );
    assert!(frames.iter().all(|f| sets(f).is_empty()));
    frames.push(h.frame(vec![press(at + Vec2::new(70.0, 0.0), false)]));
    frames.push(h.frame(vec![]));
    let recorded: Vec<PostParams> = frames.iter().flat_map(|f| sets(f)).collect();
    assert_eq!(recorded.len(), 1, "one drag, one undo step: {recorded:?}");
    assert!(recorded[0].bloom_intensity > bloom().bloom_intensity);
    assert_eq!(
        PostParams {
            bloom_intensity: bloom().bloom_intensity,
            ..recorded[0]
        },
        bloom()
    );
}

#[test]
fn reset_restores_the_default_post_processing_in_one_step() {
    let mut h = post_only();
    set(
        &mut h,
        PostParams {
            bloom_radius: 0.9,
            taa: true,
            ..bloom()
        },
    );
    let at = h.centre("post-reset");
    let sent = h.click(at);
    assert_eq!(sets(&sent), vec![PostParams::default()], "{sent:?}");
    // Nothing to reset: no step recorded.
    let at = h.centre("post-reset");
    assert!(sets(&h.click(at)).is_empty());
}

#[test]
fn every_post_processing_text_exists_in_both_languages() {
    use crate::strings::{PostText as T, post};
    let all = [
        T::Title,
        T::Hint,
        T::Bloom,
        T::BloomHint,
        T::Threshold,
        T::ThresholdHint,
        T::Intensity,
        T::IntensityHint,
        T::Radius,
        T::RadiusHint,
        T::Taa,
        T::TaaHint,
        T::Feedback,
        T::FeedbackHint,
        T::Reset,
    ];
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        for text in all {
            let shown = post(text);
            assert!(
                !shown.is_empty() && !shown.starts_with("post-"),
                "{language:?} {text:?}: {shown}"
            );
        }
        let label = crate::strings::command_label("scene.set_post");
        assert!(!label.contains("cmd-"), "{language:?}: {label}");
    }
}
