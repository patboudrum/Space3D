//! Texts of the reasons an operator gives for refusing a parameter, a selection or a
//! configuration (typed in `space3d-mesh`, so every one has a French and an English sentence).

use space3d_core::{MeshParam as Param, ParamProblem, SelectionProblem, UnsupportedCase};
use space3d_i18n::{t, t_args};

/// The name of a parameter, as the user knows it.
pub(super) fn param(param: Param) -> String {
    t(match param {
        Param::Radius => "error-param-radius",
        Param::Height => "error-param-height",
        Param::Width => "error-param-width",
        Param::Depth => "error-param-depth",
        Param::Segments => "error-param-segments",
        Param::Rings => "error-param-rings",
        Param::MajorRadius => "error-param-major-radius",
        Param::MinorRadius => "error-param-minor-radius",
        Param::MajorSegments => "error-param-major-segments",
        Param::MinorSegments => "error-param-minor-segments",
        Param::XSegments => "error-param-x-segments",
        Param::ZSegments => "error-param-z-segments",
        Param::SizeX => "error-param-size-x",
        Param::SizeY => "error-param-size-y",
        Param::SizeZ => "error-param-size-z",
        Param::Thickness => "error-param-thickness",
        Param::Distance => "error-param-distance",
        Param::Profile => "error-param-profile",
        Param::Count => "error-param-count",
        Param::Relative => "error-param-relative",
        Param::Constant => "error-param-constant",
        Param::Pivot => "error-param-pivot",
        Param::Normal => "error-param-normal",
        Param::Offset => "error-param-offset",
        Param::Angle => "error-param-angle",
        Param::MergeDistance => "error-param-merge-distance",
    })
}

/// What is wrong with a parameter.
pub(super) fn param_problem(problem: ParamProblem) -> String {
    let key = match problem {
        ParamProblem::NotPositive => "error-problem-not-positive",
        ParamProblem::NotFinite => "error-problem-not-finite",
        ParamProblem::Zero => "error-problem-zero",
        ParamProblem::Negative => "error-problem-negative",
        ParamProblem::NoDirection => "error-problem-no-direction",
        ParamProblem::OutOfRange { min, max } => {
            return t_args(
                "error-problem-out-of-range",
                &[("min", &min.to_string()), ("max", &max.to_string())],
            );
        }
        ParamProblem::NotSmallerThanMajor => "error-problem-not-smaller-than-major",
        ParamProblem::CollapsesFace => "error-problem-collapses-face",
        ParamProblem::CollapsesOrFlipsFace => "error-problem-collapses-or-flips-face",
        ParamProblem::ExceedsEdge => "error-problem-exceeds-edge",
        ParamProblem::OffsetTooLarge => "error-problem-offset-too-large",
    };
    t(key)
}

/// Why a selection cannot be used.
pub(super) fn selection_problem(problem: SelectionProblem) -> String {
    t(match problem {
        SelectionProblem::NoFace => "error-sel-no-face",
        SelectionProblem::FaceMissing => "error-sel-face-missing",
        SelectionProblem::FaceTwice => "error-sel-face-twice",
        SelectionProblem::NoEdge => "error-sel-no-edge",
        SelectionProblem::EdgeMissing => "error-sel-edge-missing",
        SelectionProblem::BoundaryEdge => "error-sel-boundary-edge",
        SelectionProblem::NoVertex => "error-sel-no-vertex",
        SelectionProblem::VertexMissing => "error-sel-vertex-missing",
        SelectionProblem::NoNormal => "error-sel-no-normal",
    })
}

/// A valid configuration an operator does not handle.
pub(super) fn unsupported_case(case: UnsupportedCase) -> String {
    t(match case {
        UnsupportedCase::BevelGrazesBoundary => "error-case-bevel-grazes-boundary",
        UnsupportedCase::BevelMissesBoundaryVertex => "error-case-bevel-misses-boundary-vertex",
        UnsupportedCase::BevelLoneEdgeValence => "error-case-bevel-lone-edge-valence",
        UnsupportedCase::BevelGrazesEdge => "error-case-bevel-grazes-edge",
        UnsupportedCase::ArrayEmpty => "error-case-array-empty",
        UnsupportedCase::MirrorEmpty => "error-case-mirror-empty",
        UnsupportedCase::DegenerateFace => "error-case-degenerate-face",
        UnsupportedCase::EdgesFoldBack => "error-case-edges-fold-back",
    })
}

#[cfg(test)]
#[path = "problems_tests.rs"]
mod tests;
