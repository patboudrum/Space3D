//! Texts of the errors of the mesh engine and of the scene edits that carry its reasons.
//!
//! The error types (`space3d-mesh`, `space3d-core`) have English messages, for the log; this is
//! where a variant becomes a sentence in the selected language.

use space3d_core::{BooleanError, BooleanRefusal, MeshError, SceneError};
use space3d_i18n::{t, t_args};

/// The reason a boolean was refused or failed.
fn boolean_refusal(refusal: BooleanRefusal) -> String {
    t(match refusal {
        BooleanRefusal::NeedsTool => "error-boolean-needs-tool",
        BooleanRefusal::SameObject => "error-boolean-same-object",
        BooleanRefusal::DuplicateTool => "error-boolean-duplicate-tool",
        BooleanRefusal::ToolHasChildren => "error-boolean-tool-has-children",
        BooleanRefusal::Stale => "error-stale",
    })
}

fn boolean_error(error: &BooleanError) -> String {
    t(match error {
        BooleanError::OpenMesh => "error-boolean-open-mesh",
        BooleanError::BadTransform => "error-boolean-bad-transform",
        BooleanError::MissingTool => "error-boolean-missing-tool",
        BooleanError::EmptyResult => "error-boolean-empty",
        // The detail is English and goes to the log.
        BooleanError::Engine(_) => "error-boolean-engine",
    })
}

/// A mesh error in the selected language (a reason an operator gives for itself stays as the
/// operator wrote it, inside a translated sentence).
pub fn mesh_error(error: &MeshError) -> String {
    let n = |value: &dyn ToString| value.to_string();
    match error {
        MeshError::Boolean(error) => boolean_error(error),
        MeshError::VertexOutOfRange {
            face,
            vertex,
            count,
        } => t_args(
            "error-mesh-vertex-out-of-range",
            &[
                ("face", &n(face)),
                ("vertex", &n(vertex)),
                ("count", &n(count)),
            ],
        ),
        MeshError::FaceTooSmall { face, len } => t_args(
            "error-mesh-face-too-small",
            &[("face", &n(face)), ("len", &n(len))],
        ),
        MeshError::RepeatedVertex { face, vertex } => t_args(
            "error-mesh-repeated-vertex",
            &[("face", &n(face)), ("vertex", &n(vertex))],
        ),
        MeshError::DuplicateEdge { from, to, face } => t_args(
            "error-mesh-duplicate-edge",
            &[("from", &n(from)), ("to", &n(to)), ("face", &n(face))],
        ),
        MeshError::PinchedVertex { vertex } => {
            t_args("error-mesh-pinched-vertex", &[("vertex", &n(vertex))])
        }
        MeshError::UnusedVertex { vertex } => {
            t_args("error-mesh-unused-vertex", &[("vertex", &n(vertex))])
        }
        MeshError::NonFinitePosition { vertex } => {
            t_args("error-mesh-non-finite", &[("vertex", &n(vertex))])
        }
        MeshError::Cancelled => t("error-mesh-cancelled"),
        MeshError::TooLarge => t("error-mesh-too-large"),
        MeshError::InvalidParameter { name, reason } => t_args(
            "error-mesh-invalid-parameter",
            &[("name", name), ("reason", reason)],
        ),
        MeshError::InvalidSelection { reason } => {
            t_args("error-mesh-invalid-selection", &[("reason", reason)])
        }
        MeshError::Unsupported { reason } => {
            t_args("error-mesh-unsupported", &[("reason", reason)])
        }
        MeshError::Corrupt(detail) => t_args("error-mesh-corrupt", &[("detail", detail)]),
    }
}

/// A modifier of a stack that cannot be applied (`index` is the 1-based position).
fn modifier_error(index: usize, error: &MeshError) -> String {
    t_args(
        "error-modifier",
        &[
            ("index", &index.to_string()),
            ("reason", &mesh_error(error)),
        ],
    )
}

/// The status-bar text of a failed scene edit: the errors that carry a reason as data are
/// translated, any other one keeps its own (English) message.
pub fn edit_failed(error: &SceneError) -> String {
    let reason = match error {
        SceneError::Boolean(refusal) => boolean_refusal(*refusal),
        SceneError::Mesh(error) => mesh_error(error),
        SceneError::Modifier { index, error } => modifier_error(index + 1, error),
        other => return super::edit_failed(other),
    };
    t_args("edit-failed", &[("error", &reason)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use space3d_i18n::Language;

    /// One of every variant: a new variant breaks the `match` of `mesh_error`, and this list is
    /// where its two texts are checked.
    fn every_error() -> Vec<MeshError> {
        vec![
            MeshError::VertexOutOfRange {
                face: 1,
                vertex: 2,
                count: 3,
            },
            MeshError::FaceTooSmall { face: 1, len: 2 },
            MeshError::RepeatedVertex { face: 1, vertex: 2 },
            MeshError::DuplicateEdge {
                from: 1,
                to: 2,
                face: 3,
            },
            MeshError::PinchedVertex { vertex: 4 },
            MeshError::UnusedVertex { vertex: 4 },
            MeshError::NonFinitePosition { vertex: 4 },
            MeshError::Cancelled,
            MeshError::TooLarge,
            MeshError::InvalidParameter {
                name: "radius",
                reason: "too big",
            },
            MeshError::InvalidSelection { reason: "nothing" },
            MeshError::Unsupported { reason: "this" },
            MeshError::Corrupt("detail".into()),
            BooleanError::OpenMesh.into(),
            BooleanError::BadTransform.into(),
            BooleanError::MissingTool.into(),
            BooleanError::EmptyResult.into(),
            BooleanError::Engine("secret detail".into()).into(),
        ]
    }

    #[test]
    fn every_engine_error_has_a_text_in_both_languages() {
        for language in [Language::Fr, Language::En] {
            space3d_i18n::set_language(language);
            for error in every_error() {
                let text = mesh_error(&error);
                assert!(
                    !text.starts_with("error-"),
                    "{language:?}: no text for {error:?}"
                );
                assert!(!text.contains("{ $"), "{language:?}: unfilled {text}");
                assert!(!text.is_empty());
            }
        }
        space3d_i18n::set_language(Language::En);
    }

    #[test]
    fn the_french_text_is_not_the_english_message() {
        space3d_i18n::set_language(Language::Fr);
        for error in every_error() {
            if matches!(error, MeshError::InvalidParameter { .. }) {
                continue; // the operator's own reason stays in the sentence
            }
            assert_ne!(mesh_error(&error), error.to_string(), "{error:?}");
        }
        space3d_i18n::set_language(Language::En);
    }

    #[test]
    fn the_engine_detail_is_left_to_the_log() {
        let error: MeshError = BooleanError::Engine("secret detail".into()).into();
        for language in [Language::Fr, Language::En] {
            space3d_i18n::set_language(language);
            assert!(!mesh_error(&error).contains("secret detail"));
        }
        assert!(
            error.to_string().contains("secret detail"),
            "the log has it"
        );
        space3d_i18n::set_language(Language::En);
    }

    #[test]
    fn every_refusal_has_a_text_and_an_edit_wraps_it() {
        space3d_i18n::set_language(Language::Fr);
        for refusal in [
            BooleanRefusal::NeedsTool,
            BooleanRefusal::SameObject,
            BooleanRefusal::DuplicateTool,
            BooleanRefusal::ToolHasChildren,
            BooleanRefusal::Stale,
        ] {
            let text = edit_failed(&SceneError::Boolean(refusal));
            assert!(text.starts_with("Échec de la modification : "), "{text}");
            assert!(!text.contains("error-"), "{text}");
            assert!(!text.contains(&refusal.to_string()), "{text}");
        }
        let modifier = SceneError::Modifier {
            index: 1,
            error: BooleanError::EmptyResult.into(),
        };
        assert!(
            edit_failed(&modifier).contains("Modificateur 2 : "),
            "1-based"
        );
        // Anything else keeps its own message.
        let other = SceneError::MeshEdit("raw".into());
        assert_eq!(edit_failed(&other), super::super::edit_failed(&other));
        space3d_i18n::set_language(Language::En);
    }
}
