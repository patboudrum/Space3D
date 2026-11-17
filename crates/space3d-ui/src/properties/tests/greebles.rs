//! The greebles section of the Properties panel, driven by simulated clicks.

use space3d_core::{GreebleStyle, ScatterParams};

use super::*;
use crate::strings::GreebleText;

fn has(h: &Harness, name: &str) -> bool {
    h.panel.marks.iter().any(|(n, _)| n == name)
}

/// The only `Scatter` request among `requests`.
fn scatter(requests: &[EditRequest]) -> (Vec<u32>, ScatterParams) {
    let [EditRequest::Scatter { faces, params, .. }] = requests else {
        panic!("expected exactly one Scatter, got {requests:?}");
    };
    (faces.clone(), *params)
}

fn faces(h: &Harness) -> usize {
    h.scene
        .node(h.node)
        .unwrap()
        .base_mesh()
        .unwrap()
        .face_count()
}

#[test]
fn the_section_exists_in_both_languages_and_asks_for_nothing_by_itself() {
    for language in Language::ALL {
        let mut h = Harness::cube(vec![]);
        space3d_i18n::set_language(language);
        for _ in 0..3 {
            assert!(h.frame(vec![]).is_empty(), "{language:?}");
        }
        for name in [
            "greeble-face",
            "greeble-whole",
            "greeble-style",
            "greeble-density",
            "greeble-min-size",
            "greeble-max-size",
            "greeble-seed",
            "greeble-apply",
        ] {
            assert!(has(&h, name), "{name} ({language:?})");
        }
    }
}

#[test]
fn without_a_selected_face_scatter_goes_to_the_whole_object() {
    let mut h = Harness::cube(vec![]);
    let before = faces(&h);
    let at = h.centre("greeble-apply");
    let (face, params) = scatter(&h.click(at));
    assert!(face.is_empty());
    assert_eq!(params, ScatterParams::default());
    assert!(faces(&h) > before, "parts were added");
}

#[test]
fn with_a_face_selected_it_scatters_there_until_whole_object_is_picked() {
    let mut h = Harness::cube(vec![]);
    h.faces = vec![3];
    let at = h.centre("greeble-apply");
    let (face, _) = scatter(&h.click(at));
    assert_eq!(face, vec![3]);

    let whole = h.centre("greeble-whole");
    assert!(h.click(whole).is_empty(), "picking a scope sends nothing");
    let at = h.centre("greeble-apply");
    assert!(scatter(&h.click(at)).0.is_empty());

    let on_face = h.centre("greeble-face");
    h.click(on_face);
    let at = h.centre("greeble-apply");
    assert_eq!(scatter(&h.click(at)).0, vec![3]);
}

#[test]
fn with_several_faces_selected_it_scatters_on_all_of_them() {
    let mut h = Harness::cube(vec![]);
    h.faces = vec![3, 0, 5];
    let at = h.centre("greeble-apply");
    let (faces, _) = scatter(&h.click(at));
    assert_eq!(faces, vec![3, 0, 5]);
    assert!(
        h.rect("greeble-face").width() > 0.0,
        "the selection scope can be chosen"
    );
}

#[test]
fn the_seed_advances_after_each_use_so_a_second_scatter_differs() {
    let mut h = Harness::cube(vec![]);
    let at = h.centre("greeble-apply");
    let (_, first) = scatter(&h.click(at));
    let (_, second) = scatter(&h.click(at));
    assert_eq!(second.seed, first.seed + 1);
    assert_eq!(second.style, first.style);
}

#[test]
fn every_style_and_text_is_translated() {
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        for style in GreebleStyle::ALL {
            let key = format!("greeble-style-{}", style.id());
            assert_ne!(space3d_i18n::t(&key), key, "{language:?}");
        }
        for text in [
            GreebleText::Title,
            GreebleText::Hint,
            GreebleText::Face,
            GreebleText::FaceHint,
            GreebleText::Whole,
            GreebleText::WholeHint,
            GreebleText::Style,
            GreebleText::Density,
            GreebleText::DensityHint,
            GreebleText::MinSize,
            GreebleText::MaxSize,
            GreebleText::SizeHint,
            GreebleText::Seed,
            GreebleText::Apply,
        ] {
            let shown = strings::greeble_text(text);
            assert!(
                !shown.is_empty() && !shown.starts_with("greeble-"),
                "{text:?}"
            );
        }
    }
}
