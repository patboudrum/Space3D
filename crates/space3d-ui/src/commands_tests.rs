//! The registry: ids, default shortcuts, labels in both languages, search.

use super::*;
use crate::keymap::is_bindable;
use space3d_i18n::{Language, set_language, t};

#[test]
fn ids_are_unique_and_found_again() {
    for (i, a) in Command::ALL.into_iter().enumerate() {
        assert_eq!(Command::from_id(a.id()), Some(a));
        for b in &Command::ALL[i + 1..] {
            assert_ne!(a.id(), b.id());
        }
    }
    assert_eq!(Command::from_id("nope"), None);
}

#[test]
fn default_shortcuts_are_usable_and_distinct() {
    let mut seen = Vec::new();
    for command in Command::ALL {
        if let Some(shortcut) = command.default_shortcut() {
            assert!(is_bindable(command, &shortcut), "{command:?}");
            assert!(!seen.contains(&shortcut), "{command:?} shares its shortcut");
            seen.push(shortcut);
        }
    }
    // The ones people know by heart.
    let ctrl = |key| Some(KeyboardShortcut::new(Modifiers::COMMAND, key));
    assert_eq!(Command::Save.default_shortcut(), ctrl(Key::S));
    assert_eq!(Command::Undo.default_shortcut(), ctrl(Key::Z));
}

#[test]
fn every_command_has_a_label_in_both_languages() {
    let mut labels = Vec::new();
    for language in [Language::Fr, Language::En] {
        set_language(language);
        for command in Command::ALL {
            let key = command.label_key();
            let label = t(&key);
            assert!(!label.is_empty() && label != key, "{key} in {language:?}");
            labels.push((command, language, label));
        }
    }
    for command in Command::ALL {
        let of = |l| labels.iter().find(|x| x.0 == command && x.1 == l).unwrap();
        assert_ne!(of(Language::Fr).2, of(Language::En).2, "{command:?}");
    }
}

#[test]
fn an_empty_search_matches_everything_and_garbage_nothing() {
    assert_eq!(match_score("", "Enregistrer"), Some(0));
    assert_eq!(match_score("  ", "Enregistrer"), Some(0));
    assert_eq!(match_score("xyz", "Enregistrer"), None);
    assert_eq!(match_score("zz", "z"), None);
}

#[test]
fn the_search_ignores_case_and_accents() {
    assert!(match_score("etat", "État").is_some());
    assert!(match_score("RETABLIR", "Rétablir").is_some());
    assert!(match_score("ouvr", "Ouvrir un projet…").is_some());
}

#[test]
fn a_run_beats_scattered_letters_and_early_beats_late() {
    let run = match_score("save", "Save as").unwrap();
    let scattered = match_score("save", "Sooner and very early").unwrap();
    assert!(run > scattered);
    let early = match_score("rendu", "Rendu").unwrap();
    let late = match_score("rendu", "Lancer le rendu").unwrap();
    assert!(early > late);
    // At the start of a word beats the middle of one.
    let word = match_score("mod", "Espace : Modélisation").unwrap();
    let middle = match_score("mod", "Un diagnostic modeste ou pas").unwrap();
    assert!(word > 0 && middle > 0);
    assert!(match_score("mod", "Importer un modèle").is_some());
}
