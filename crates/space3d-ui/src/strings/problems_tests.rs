use std::collections::HashSet;

use space3d_core::MeshError;
use space3d_i18n::Language;

use super::*;

/// Every parameter. A new variant breaks the `match` of [`param`]; this list is where its two
/// texts are checked.
fn params() -> Vec<(Param, &'static str)> {
    use Param::*;
    vec![
        (Radius, "error-param-radius"),
        (Height, "error-param-height"),
        (Width, "error-param-width"),
        (Depth, "error-param-depth"),
        (Segments, "error-param-segments"),
        (Rings, "error-param-rings"),
        (MajorRadius, "error-param-major-radius"),
        (MinorRadius, "error-param-minor-radius"),
        (MajorSegments, "error-param-major-segments"),
        (MinorSegments, "error-param-minor-segments"),
        (XSegments, "error-param-x-segments"),
        (ZSegments, "error-param-z-segments"),
        (SizeX, "error-param-size-x"),
        (SizeY, "error-param-size-y"),
        (SizeZ, "error-param-size-z"),
        (Thickness, "error-param-thickness"),
        (Distance, "error-param-distance"),
        (Profile, "error-param-profile"),
        (Count, "error-param-count"),
        (Relative, "error-param-relative"),
        (Constant, "error-param-constant"),
        (Pivot, "error-param-pivot"),
        (Normal, "error-param-normal"),
        (Offset, "error-param-offset"),
        (Angle, "error-param-angle"),
        (MergeDistance, "error-param-merge-distance"),
    ]
}

fn problems() -> Vec<(ParamProblem, &'static str)> {
    use ParamProblem::*;
    vec![
        (NotPositive, "error-problem-not-positive"),
        (NotFinite, "error-problem-not-finite"),
        (Zero, "error-problem-zero"),
        (Negative, "error-problem-negative"),
        (NoDirection, "error-problem-no-direction"),
        (
            OutOfRange {
                min: -360,
                max: 360,
            },
            "error-problem-out-of-range",
        ),
        (NotSmallerThanMajor, "error-problem-not-smaller-than-major"),
        (CollapsesFace, "error-problem-collapses-face"),
        (
            CollapsesOrFlipsFace,
            "error-problem-collapses-or-flips-face",
        ),
        (ExceedsEdge, "error-problem-exceeds-edge"),
        (OffsetTooLarge, "error-problem-offset-too-large"),
    ]
}

fn selections() -> Vec<(SelectionProblem, &'static str)> {
    use SelectionProblem::*;
    vec![
        (NoFace, "error-sel-no-face"),
        (FaceMissing, "error-sel-face-missing"),
        (FaceTwice, "error-sel-face-twice"),
        (NoEdge, "error-sel-no-edge"),
        (EdgeMissing, "error-sel-edge-missing"),
        (BoundaryEdge, "error-sel-boundary-edge"),
        (NoVertex, "error-sel-no-vertex"),
        (VertexMissing, "error-sel-vertex-missing"),
        (NoNormal, "error-sel-no-normal"),
    ]
}

fn cases() -> Vec<(UnsupportedCase, &'static str)> {
    use UnsupportedCase::*;
    vec![
        (BevelGrazesBoundary, "error-case-bevel-grazes-boundary"),
        (
            BevelMissesBoundaryVertex,
            "error-case-bevel-misses-boundary-vertex",
        ),
        (BevelLoneEdgeValence, "error-case-bevel-lone-edge-valence"),
        (BevelGrazesEdge, "error-case-bevel-grazes-edge"),
        (ArrayEmpty, "error-case-array-empty"),
        (MirrorEmpty, "error-case-mirror-empty"),
        (DegenerateFace, "error-case-degenerate-face"),
        (EdgesFoldBack, "error-case-edges-fold-back"),
    ]
}

/// Every text of the module, in the selected language.
fn texts() -> Vec<(String, String)> {
    let mut out = Vec::new();
    out.extend(
        params()
            .into_iter()
            .map(|(p, _)| (format!("{p:?}"), param(p))),
    );
    out.extend(
        problems()
            .into_iter()
            .map(|(p, _)| (format!("{p:?}"), param_problem(p))),
    );
    out.extend(
        selections()
            .into_iter()
            .map(|(p, _)| (format!("{p:?}"), selection_problem(p))),
    );
    out.extend(
        cases()
            .into_iter()
            .map(|(p, _)| (format!("{p:?}"), unsupported_case(p))),
    );
    out
}

#[test]
fn every_reason_has_a_text_in_both_languages() {
    for language in [Language::Fr, Language::En] {
        space3d_i18n::set_language(language);
        for (what, text) in texts() {
            assert!(!text.is_empty(), "{language:?}: {what}");
            assert!(
                !text.starts_with("error-"),
                "{language:?}: no text for {what}"
            );
            assert!(!text.contains("{ $"), "{language:?}: unfilled {text}");
        }
    }
    space3d_i18n::set_language(Language::En);
}

#[test]
fn no_two_reasons_share_a_text() {
    for language in [Language::Fr, Language::En] {
        space3d_i18n::set_language(language);
        // Parameters, problems, selections and cases are separate groups: a parameter can be
        // called like nothing else, and so can a problem.
        for group in [
            params()
                .into_iter()
                .map(|(p, _)| param(p))
                .collect::<Vec<_>>(),
            problems()
                .into_iter()
                .map(|(p, _)| param_problem(p))
                .collect(),
            selections()
                .into_iter()
                .map(|(p, _)| selection_problem(p))
                .collect(),
            cases()
                .into_iter()
                .map(|(p, _)| unsupported_case(p))
                .collect(),
        ] {
            let distinct: HashSet<_> = group.iter().collect();
            assert_eq!(distinct.len(), group.len(), "{language:?}: {group:?}");
        }
    }
    space3d_i18n::set_language(Language::En);
}

#[test]
fn the_french_text_is_not_the_english_message() {
    space3d_i18n::set_language(Language::Fr);
    for (p, _) in problems() {
        assert_ne!(param_problem(p), p.to_string(), "{p:?}");
    }
    for (p, _) in selections() {
        assert_ne!(selection_problem(p), p.to_string(), "{p:?}");
    }
    for (p, _) in cases() {
        assert_ne!(unsupported_case(p), p.to_string(), "{p:?}");
    }
    space3d_i18n::set_language(Language::En);
}

#[test]
fn a_sentence_has_the_parameter_and_its_reason() {
    let error = MeshError::InvalidParameter {
        param: Param::MinorRadius,
        problem: ParamProblem::NotSmallerThanMajor,
    };
    space3d_i18n::set_language(Language::Fr);
    assert_eq!(
        crate::strings::errors::mesh_error(&error),
        "Paramètre « Petit rayon » invalide : doit être plus petit que le grand rayon."
    );
    let range = MeshError::InvalidParameter {
        param: Param::Count,
        problem: ParamProblem::OutOfRange { min: 1, max: 256 },
    };
    assert_eq!(
        crate::strings::errors::mesh_error(&range),
        "Paramètre « Nombre de copies » invalide : doit être compris entre 1 et 256."
    );
    space3d_i18n::set_language(Language::En);
    assert_eq!(
        crate::strings::errors::mesh_error(&error),
        "Invalid parameter \"minor radius\": must be smaller than the major radius."
    );
    let selection = MeshError::InvalidSelection {
        problem: SelectionProblem::BoundaryEdge,
    };
    space3d_i18n::set_language(Language::Fr);
    assert_eq!(
        crate::strings::errors::mesh_error(&selection),
        "Sélection invalide : une arête du bord ne peut pas être chanfreinée."
    );
    let case = MeshError::Unsupported {
        case: UnsupportedCase::MirrorEmpty,
    };
    assert_eq!(
        crate::strings::errors::mesh_error(&case),
        "Configuration non gérée : la symétrie ne laisserait aucune face."
    );
    space3d_i18n::set_language(Language::En);
}

#[test]
fn the_english_message_of_the_engine_is_kept_for_the_log() {
    let error = MeshError::InvalidParameter {
        param: Param::MajorSegments,
        problem: ParamProblem::OutOfRange { min: 3, max: 1024 },
    };
    assert_eq!(
        error.to_string(),
        "invalid parameter `major_segments`: must be between 3 and 1024"
    );
}

/// Each variant is shown with **its own** text, not another one's (the lists above carry the
/// key each variant must use).
#[test]
fn each_reason_uses_its_own_key() {
    for language in [Language::Fr, Language::En] {
        space3d_i18n::set_language(language);
        for (p, key) in params() {
            assert_eq!(param(p), space3d_i18n::t(key), "{p:?}");
        }
        for (p, key) in selections() {
            assert_eq!(selection_problem(p), space3d_i18n::t(key), "{p:?}");
        }
        for (p, key) in cases() {
            assert_eq!(unsupported_case(p), space3d_i18n::t(key), "{p:?}");
        }
        for (p, key) in problems() {
            if !matches!(p, ParamProblem::OutOfRange { .. }) {
                assert_eq!(param_problem(p), space3d_i18n::t(key), "{p:?}");
            }
        }
    }
    space3d_i18n::set_language(Language::En);
}
