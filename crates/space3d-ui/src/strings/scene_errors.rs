//! Texts of the scene edit errors.
//!
//! `SceneError` has English messages, for the log; this is where every variant becomes a
//! sentence in the selected language. The `match` is exhaustive: a new variant does not build
//! until it has a text (and `every_scene_error` below lists it for the two-language check).

use space3d_core::{NodeId, SceneError, SelectionError};
use space3d_i18n::{t, t_args};

use super::errors::{boolean_refusal, mesh_error, modifier_error};

fn node_text(key: &str, node: NodeId) -> String {
    t_args(key, &[("node", &node.raw().to_string())])
}

fn reason_text(key: &str, reason: &str) -> String {
    t_args(key, &[("reason", reason)])
}

fn selection(error: SelectionError) -> String {
    t(match error {
        SelectionError::NoFace => "error-selection-no-face",
        SelectionError::FaceMissing => "error-selection-face-missing",
        SelectionError::NoEdge => "error-selection-no-edge",
        SelectionError::EdgeMissing => "error-selection-edge-missing",
        SelectionError::NoVertex => "error-selection-no-vertex",
        SelectionError::VertexMissing => "error-selection-vertex-missing",
        SelectionError::Nothing => "error-selection-nothing",
    })
}

/// The reason of a failed scene edit in the selected language. The reasons that a check gives
/// as text (`Invalid*`, `Generation`) stay as the check wrote them, inside a translated sentence.
pub fn scene_error(error: &SceneError) -> String {
    match error {
        SceneError::NotFound(id) => node_text("error-scene-not-found", *id),
        SceneError::DuplicateId(id) => node_text("error-scene-duplicate-id", *id),
        SceneError::Cycle(id) => node_text("error-scene-cycle", *id),
        SceneError::NotApplied => t("error-scene-not-applied"),
        SceneError::NotAMesh(id) => node_text("error-scene-not-a-mesh", *id),
        SceneError::NotAPlanet(id) => node_text("error-scene-not-a-planet", *id),
        SceneError::NotAStar(id) => node_text("error-scene-not-a-star", *id),
        SceneError::NotALight(id) => node_text("error-scene-not-a-light", *id),
        SceneError::NotAVolume(id) => node_text("error-scene-not-a-volume", *id),
        SceneError::NotGenerated(id) => node_text("error-scene-not-generated", *id),
        SceneError::Inconsistent(id) => node_text("error-scene-inconsistent", *id),
        SceneError::MaterialNotFound(id) => {
            t_args("error-scene-material-not-found", &[("id", &id.to_string())])
        }
        SceneError::ImageNotFound(id) => {
            t_args("error-scene-image-not-found", &[("id", &id.to_string())])
        }
        SceneError::InvalidWorld(why) => reason_text("error-scene-invalid-world", why),
        SceneError::InvalidPlanet(why) => reason_text("error-scene-invalid-planet", why),
        SceneError::InvalidStar(why) => reason_text("error-scene-invalid-star", why),
        SceneError::InvalidLight(why) => reason_text("error-scene-invalid-light", why),
        SceneError::InvalidVolume(why) => reason_text("error-scene-invalid-volume", why),
        SceneError::InvalidLens(why) => reason_text("error-scene-invalid-lens", why),
        SceneError::InvalidFog(why) => reason_text("error-scene-invalid-fog", why),
        SceneError::InvalidShadows(why) => reason_text("error-scene-invalid-shadows", why),
        SceneError::InvalidAo(why) => reason_text("error-scene-invalid-ao", why),
        SceneError::InvalidPost(why) => reason_text("error-scene-invalid-post", why),
        SceneError::InvalidCompositing(why) => reason_text("error-scene-invalid-compositing", why),
        SceneError::InvalidMaterial(why) => reason_text("error-scene-invalid-material", why),
        SceneError::Generation(why) => reason_text("error-scene-generation", why),
        SceneError::Selection(error) => selection(*error),
        SceneError::NoModifierToApply => t("error-scene-no-modifier"),
        SceneError::TooManyNodes { count, limit } => t_args(
            "error-scene-too-many-nodes",
            &[("count", &count.to_string()), ("limit", &limit.to_string())],
        ),
        SceneError::Boolean(refusal) => boolean_refusal(*refusal),
        SceneError::Mesh(error) => mesh_error(error),
        SceneError::Modifier { index, error } => modifier_error(index + 1, error),
    }
}

/// The status-bar text of a failed scene edit.
pub fn edit_failed(error: &SceneError) -> String {
    t_args("edit-failed", &[("error", &scene_error(error))])
}

#[cfg(test)]
mod tests {
    use super::*;
    use space3d_core::{BooleanError, BooleanRefusal, MeshError};
    use space3d_i18n::Language;

    fn some_id() -> NodeId {
        space3d_core::Scene::default().allocate_id()
    }

    /// One of every variant, with the reason a check would give where there is one.
    fn every_scene_error() -> Vec<SceneError> {
        let id = some_id();
        let why = || "radius out of range".to_string();
        let mut all = vec![
            SceneError::NotFound(id),
            SceneError::DuplicateId(id),
            SceneError::Cycle(id),
            SceneError::NotApplied,
            SceneError::NotAMesh(id),
            SceneError::NotAPlanet(id),
            SceneError::NotAStar(id),
            SceneError::NotALight(id),
            SceneError::NotAVolume(id),
            SceneError::NotGenerated(id),
            SceneError::Inconsistent(id),
            SceneError::MaterialNotFound(3),
            SceneError::ImageNotFound(4),
            SceneError::InvalidWorld(why()),
            SceneError::InvalidPlanet(why()),
            SceneError::InvalidStar(why()),
            SceneError::InvalidLight(why()),
            SceneError::InvalidVolume(why()),
            SceneError::InvalidLens(why()),
            SceneError::InvalidFog(why()),
            SceneError::InvalidShadows(why()),
            SceneError::InvalidAo(why()),
            SceneError::InvalidPost(why()),
            SceneError::InvalidCompositing(why()),
            SceneError::InvalidMaterial(why()),
            SceneError::Generation(why()),
            SceneError::NoModifierToApply,
            SceneError::TooManyNodes {
                count: 120_000,
                limit: 100_000,
            },
            SceneError::Mesh(MeshError::Cancelled),
            SceneError::Modifier {
                index: 1,
                error: BooleanError::EmptyResult.into(),
            },
        ];
        all.extend(
            [
                SelectionError::NoFace,
                SelectionError::FaceMissing,
                SelectionError::NoEdge,
                SelectionError::EdgeMissing,
                SelectionError::NoVertex,
                SelectionError::VertexMissing,
                SelectionError::Nothing,
            ]
            .map(SceneError::Selection),
        );
        all.extend(
            [
                BooleanRefusal::NeedsTool,
                BooleanRefusal::SameObject,
                BooleanRefusal::DuplicateTool,
                BooleanRefusal::ToolHasChildren,
                BooleanRefusal::Busy,
                BooleanRefusal::Waiting,
                BooleanRefusal::Stale,
            ]
            .map(SceneError::Boolean),
        );
        all
    }

    #[test]
    fn every_scene_error_has_a_text_in_both_languages() {
        for language in [Language::Fr, Language::En] {
            space3d_i18n::set_language(language);
            for error in every_scene_error() {
                let text = scene_error(&error);
                assert!(!text.is_empty(), "{language:?}: {error:?}");
                assert!(
                    !text.contains("error-") && !text.contains("run-"),
                    "{language:?}: no text for {error:?}: {text}"
                );
                assert!(!text.contains("{ $"), "{language:?}: unfilled {text}");
                let sentence = edit_failed(&error);
                assert!(sentence.contains(&text), "{sentence}");
            }
        }
        space3d_i18n::set_language(Language::En);
    }

    #[test]
    fn the_french_text_is_not_the_english_message() {
        space3d_i18n::set_language(Language::Fr);
        for error in every_scene_error() {
            assert_ne!(scene_error(&error), error.to_string(), "{error:?}");
        }
        space3d_i18n::set_language(Language::En);
    }

    #[test]
    fn no_two_variants_share_a_text() {
        for language in [Language::Fr, Language::En] {
            space3d_i18n::set_language(language);
            let mut seen = std::collections::BTreeMap::new();
            for error in every_scene_error() {
                if let Some(other) = seen.insert(scene_error(&error), format!("{error:?}")) {
                    panic!("{language:?}: {error:?} and {other} read the same");
                }
            }
        }
        space3d_i18n::set_language(Language::En);
    }

    #[test]
    fn the_texts_carry_their_data() {
        space3d_i18n::set_language(Language::En);
        let id = some_id();
        assert_eq!(
            scene_error(&SceneError::NotFound(id)),
            format!("Node {} no longer exists.", id.raw())
        );
        assert_eq!(
            scene_error(&SceneError::TooManyNodes { count: 5, limit: 3 }),
            "The model has 5 nodes (the limit is 3)."
        );
        assert_eq!(
            scene_error(&SceneError::InvalidFog("density < 0".into())),
            "Invalid fog: density < 0"
        );
        assert_eq!(
            scene_error(&SceneError::Modifier {
                index: 1,
                error: BooleanError::EmptyResult.into()
            }),
            "Modifier 2: The boolean result is empty: nothing is left of the object."
        );
        space3d_i18n::set_language(Language::Fr);
        assert_eq!(
            edit_failed(&SceneError::Selection(SelectionError::NoFace)),
            "Échec de la modification : Aucune face n'est sélectionnée."
        );
        space3d_i18n::set_language(Language::En);
    }
}
