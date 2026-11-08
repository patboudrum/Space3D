//! Parity of the two languages, hot switching and placeholders.

use super::*;

#[test]
fn both_languages_parse_and_define_the_same_keys() {
    // `bundle` panics on any syntax error or duplicate key.
    let fr = keys(Language::Fr);
    let en = keys(Language::En);
    assert!(fr.len() > 80, "too few keys parsed: {}", fr.len());
    assert_eq!(fr, en, "fr.ftl and en.ftl must define the same keys");
}

#[test]
fn placeholders_match_between_languages() {
    let placeholders = |lang: Language, key: &str| {
        let line = lang
            .source()
            .lines()
            .find(|l| l.starts_with(&format!("{key} = ")));
        let mut names: Vec<String> = line
            .unwrap_or_default()
            .split("{ $")
            .skip(1)
            .filter_map(|rest| rest.split(" }").next())
            .map(str::to_owned)
            .collect();
        names.sort();
        names
    };
    for key in keys(Language::Fr) {
        assert_eq!(
            placeholders(Language::Fr, &key),
            placeholders(Language::En, &key),
            "placeholders of `{key}` differ between languages"
        );
    }
}

#[test]
fn language_switches_hot_and_defaults_to_french() {
    assert_eq!(language(), Language::Fr);
    assert_eq!(t("undo"), "Annuler");
    set_language(Language::En);
    assert_eq!(language(), Language::En);
    assert_eq!(t("undo"), "Undo");
    set_language(Language::Fr);
    assert_eq!(t("undo"), "Annuler");
}

#[test]
fn arguments_are_substituted_without_isolation_marks() {
    let text = t_args("window-title", &[("name", "Vaisseau"), ("mark", "*")]);
    assert_eq!(text, "Vaisseau* — Space3D");
    set_language(Language::En);
    assert_eq!(
        t_args("edit-failed", &[("error", "boom")]),
        "Edit failed: boom"
    );
}

#[test]
fn unknown_key_returns_the_key() {
    assert_eq!(t("no-such-key"), "no-such-key");
}

#[test]
fn tags_map_to_supported_languages() {
    assert_eq!(Language::from_tag("fr"), Language::Fr);
    assert_eq!(Language::from_tag("fr-CA"), Language::Fr);
    assert_eq!(Language::from_tag("fr_FR.UTF-8"), Language::Fr);
    assert_eq!(Language::from_tag("en-US"), Language::En);
    assert_eq!(Language::from_tag("de-DE"), Language::En);
    assert_eq!(Language::from_tag(""), Language::En);
    assert_eq!(LanguagePref::Fr.resolve(), Language::Fr);
    assert_eq!(LanguagePref::En.resolve(), Language::En);
}
