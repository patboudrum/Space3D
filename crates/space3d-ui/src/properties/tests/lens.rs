//! The Camera (lens) section of the Properties panel, driven by simulated clicks and drags.

use space3d_core::{LensParams, SetLens};

use super::*;

/// A harness with nothing selected: the camera and the world are the whole panel.
fn lens_only() -> Harness {
    let mut h = Harness::cube(vec![]);
    h.selected = false;
    h
}

fn has(h: &Harness, name: &str) -> bool {
    h.panel.marks.iter().any(|(n, _)| n == name)
}

fn sets(requests: &[EditRequest]) -> Vec<LensParams> {
    requests
        .iter()
        .filter_map(|r| match r {
            EditRequest::SetLens(l) => Some(*l),
            _ => None,
        })
        .collect()
}

fn set(h: &mut Harness, lens: LensParams) {
    h.history.execute(&mut h.scene, SetLens::new(lens)).unwrap();
    for _ in 0..3 {
        h.frame(vec![]);
    }
}

#[test]
fn nothing_selected_shows_the_lens_and_asks_for_nothing_in_both_languages() {
    for language in Language::ALL {
        let mut h = lens_only();
        space3d_i18n::set_language(language);
        for _ in 0..3 {
            assert!(h.frame(vec![]).is_empty(), "{language:?}");
        }
        for name in ["lens-focal", "lens-dof", "lens-reset", "world-seed"] {
            assert!(has(&h, name), "{language:?}: {name}");
        }
    }
}

#[test]
fn a_selected_object_has_a_collapsible_camera_section_too() {
    let mut h = Harness::cube(vec![]);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert!(has(&h, "lens-header") && has(&h, "world-header"));
}

#[test]
fn aperture_and_focus_only_show_when_they_matter() {
    let mut h = lens_only();
    for name in ["lens-fstop", "lens-auto-focus", "lens-focus"] {
        assert!(
            !has(&h, name),
            "{name} is meaningless without depth of field"
        );
    }
    let base = LensParams::default();
    set(&mut h, LensParams { dof: true, ..base });
    assert!(has(&h, "lens-fstop") && has(&h, "lens-auto-focus"));
    assert!(!has(&h, "lens-focus"), "auto focus follows the target");
    set(
        &mut h,
        LensParams {
            dof: true,
            auto_focus: false,
            ..base
        },
    );
    assert!(has(&h, "lens-focus"));
}

#[test]
fn the_depth_of_field_checkbox_is_one_undoable_step() {
    let mut h = lens_only();
    let at = h.centre("lens-dof");
    let sent = h.click(at);
    let recorded = sets(&sent);
    assert_eq!(recorded.len(), 1, "{sent:?}");
    assert!(recorded[0].dof);
    assert_eq!(
        LensParams {
            dof: false,
            ..recorded[0]
        },
        LensParams::default()
    );
    assert!(h.scene.lens().dof);
    h.history.undo(&mut h.scene).unwrap();
    assert!(!h.scene.lens().dof);
}

#[test]
fn dragging_the_focal_length_previews_live_then_records_one_step() {
    let mut h = lens_only();
    let at = h.centre("lens-focal");
    let mut frames = vec![h.frame(vec![Event::PointerMoved(at)])];
    frames.push(h.frame(vec![press(at, true)]));
    for step in [20.0, 45.0, 70.0] {
        frames.push(h.frame(vec![Event::PointerMoved(at + Vec2::new(step, 0.0))]));
    }
    assert!(
        frames[2..]
            .iter()
            .any(|f| f.iter().any(|r| matches!(r, EditRequest::PreviewLens(..)))),
        "shown live while the mouse is down"
    );
    assert!(frames.iter().all(|f| sets(f).is_empty()));
    frames.push(h.frame(vec![press(at + Vec2::new(70.0, 0.0), false)]));
    frames.push(h.frame(vec![]));
    let recorded: Vec<LensParams> = frames.iter().flat_map(|f| sets(f)).collect();
    assert_eq!(recorded.len(), 1, "one drag, one undo step: {recorded:?}");
    assert!(recorded[0].focal_mm > LensParams::default().focal_mm);
    assert_eq!(
        LensParams {
            focal_mm: LensParams::default().focal_mm,
            ..recorded[0]
        },
        LensParams::default()
    );
}

#[test]
fn reset_restores_the_default_lens_in_one_step() {
    let mut h = lens_only();
    set(
        &mut h,
        LensParams {
            focal_mm: 200.0,
            dof: true,
            ..LensParams::default()
        },
    );
    let at = h.centre("lens-reset");
    let sent = h.click(at);
    assert_eq!(sets(&sent), vec![LensParams::default()], "{sent:?}");
    // Nothing to reset: no step recorded.
    let at = h.centre("lens-reset");
    assert!(sets(&h.click(at)).is_empty());
}

#[test]
fn every_lens_text_exists_in_both_languages() {
    use crate::strings::{LensText as T, lens, lens_fov};
    let all = [
        T::Title,
        T::Hint,
        T::Focal,
        T::FocalHint,
        T::Dof,
        T::DofHint,
        T::FStop,
        T::FStopHint,
        T::AutoFocus,
        T::AutoFocusHint,
        T::Focus,
        T::FocusHint,
        T::Reset,
    ];
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        for text in all {
            let shown = lens(text);
            assert!(
                !shown.is_empty() && !shown.starts_with("lens-"),
                "{language:?} {text:?}: {shown}"
            );
        }
        let fov = lens_fov(45.0);
        assert!(fov.contains("45") && !fov.starts_with("lens-"), "{fov}");
    }
}
