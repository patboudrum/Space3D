//! The unit and vertical-axis texts exist in both languages and say what they should.

use space3d_i18n::{Language, set_language};
use space3d_io::{ModelIoError, UNIT_RANGE};

use super::*;
use crate::strings::import_failed;

fn every_text() -> Vec<String> {
    let mut all = vec![
        model_unit_label(),
        model_unit_prefix(),
        model_unit_suffix(),
        model_up_label(),
        model_up_y(),
        model_up_z(),
        model_convention_hint(true),
        model_convention_hint(false),
        model_unit_name(None),
    ];
    all.extend(UnitPreset::ALL.map(|p| model_unit_name(Some(p))));
    all
}

#[test]
fn every_text_exists_in_both_languages_and_differs_from_the_other_one() {
    set_language(Language::En);
    let english = every_text();
    set_language(Language::Fr);
    let french = every_text();
    for (en, fr) in english.iter().zip(&french) {
        for text in [en, fr] {
            assert!(!text.trim().is_empty(), "empty text");
            assert!(
                !text.contains("model-") && !text.contains("{ $"),
                "raw key or placeholder: {text}"
            );
        }
    }
    // Every unit name is told apart from the others, in each language.
    for texts in [&english[8..], &french[8..]] {
        let mut sorted = texts.to_vec();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), texts.len(), "unit names must differ");
    }
    assert_ne!(english[6], english[7], "import and export hints differ");
    assert_ne!(french[6], french[7]);
    assert_ne!(english[8], french[8]);
}

#[test]
fn a_refused_unit_is_explained_with_its_bounds() {
    let error: ModelIoError = ModelIoError::InvalidUnit { unit: 0.0 };
    assert_eq!(
        UNIT_RANGE,
        (1e-6, 1e6),
        "the text below quotes these bounds"
    );
    set_language(Language::En);
    assert_eq!(
        import_failed(&error.into()),
        "Could not import: Invalid file unit: 0 (expected 0.000001 to 1000000 metres per unit)."
    );
    set_language(Language::Fr);
    assert_eq!(
        import_failed(&ModelIoError::InvalidUnit { unit: 0.0 }.into()),
        "Échec de l'importation : Unité de fichier invalide : 0 (attendu : de 0.000001 à 1000000 mètre par unité)."
    );
}

#[test]
fn the_factor_field_is_framed_by_its_words() {
    set_language(Language::En);
    assert_eq!(
        format!("{}0.01{}", model_unit_prefix(), model_unit_suffix()),
        "1 unit = 0.01 m"
    );
    set_language(Language::Fr);
    assert_eq!(
        format!("{}0,01{}", model_unit_prefix(), model_unit_suffix()),
        "1 unité = 0,01 m"
    );
}
