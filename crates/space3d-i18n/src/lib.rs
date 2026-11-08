//! Fluent-based localization (FR/EN) and OS language detection.
//!
//! Texts live in `assets/i18n/{fr,en}.ftl` (embedded at build time). The current language is
//! **per thread** — set it on the UI thread, which is the only one that renders texts (worker
//! threads report values, never translated sentences); this also keeps tests independent.
//! A key missing in the current language falls back to English, then to the key itself.

use std::cell::RefCell;

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource};
use serde::{Deserialize, Serialize};
use unic_langid::LanguageIdentifier;

/// A language the interface is translated into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    /// French.
    Fr,
    /// English.
    En,
}

impl Language {
    /// Every supported language.
    pub const ALL: [Language; 2] = [Language::Fr, Language::En];

    /// Name of the language in that language (never translated).
    pub fn native_name(self) -> &'static str {
        match self {
            Language::Fr => "Français",
            Language::En => "English",
        }
    }

    /// Picks the supported language closest to a BCP-47 tag such as `fr-CA` or `en_US.UTF-8`
    /// (anything unknown is English).
    pub fn from_tag(tag: &str) -> Language {
        let primary = tag.split(['-', '_', '.']).next().unwrap_or_default();
        if primary.eq_ignore_ascii_case("fr") {
            Language::Fr
        } else {
            Language::En
        }
    }

    /// Language of the operating system (English if it cannot be determined).
    pub fn detect_os() -> Language {
        sys_locale::get_locale().map_or(Language::En, |tag| Language::from_tag(&tag))
    }

    fn source(self) -> &'static str {
        match self {
            Language::Fr => include_str!("../../../assets/i18n/fr.ftl"),
            Language::En => include_str!("../../../assets/i18n/en.ftl"),
        }
    }

    fn tag(self) -> LanguageIdentifier {
        match self {
            Language::Fr => "fr".parse(),
            Language::En => "en".parse(),
        }
        .expect("static language tag")
    }
}

/// The language the user chose: a fixed one, or follow the operating system.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LanguagePref {
    /// Use the OS language.
    #[default]
    Auto,
    /// Always French.
    Fr,
    /// Always English.
    En,
}

impl LanguagePref {
    /// The language to display now.
    pub fn resolve(self) -> Language {
        match self {
            LanguagePref::Auto => Language::detect_os(),
            LanguagePref::Fr => Language::Fr,
            LanguagePref::En => Language::En,
        }
    }
}

type Bundle = FluentBundle<FluentResource>;

/// Parses the embedded resource of a language. Panics on a malformed `.ftl`: that is a build
/// defect caught by the unit tests, not a runtime condition.
fn bundle(lang: Language) -> Bundle {
    let resource = FluentResource::try_new(lang.source().to_owned())
        .unwrap_or_else(|(_, errors)| panic!("invalid {lang:?} translations: {errors:?}"));
    let mut bundle = FluentBundle::new(vec![lang.tag()]);
    bundle.set_use_isolating(false); // no invisible direction marks in egui text
    bundle
        .add_resource(resource)
        .unwrap_or_else(|errors| panic!("duplicate {lang:?} translation keys: {errors:?}"));
    bundle
}

struct State {
    lang: Language,
    current: Bundle,
    english: Bundle,
}

thread_local! {
    // French until `set_language` is called (the project's default language).
    static STATE: RefCell<State> = RefCell::new(State {
        lang: Language::Fr,
        current: bundle(Language::Fr),
        english: bundle(Language::En),
    });
}

/// Switches the language used by [`t`] / [`t_args`] on this thread.
pub fn set_language(lang: Language) {
    STATE.with_borrow_mut(|s| {
        if s.lang != lang {
            s.lang = lang;
            s.current = bundle(lang);
        }
    });
}

/// The language currently used on this thread.
pub fn language() -> Language {
    STATE.with_borrow(|s| s.lang)
}

/// Translates `key`.
pub fn t(key: &str) -> String {
    t_args(key, &[])
}

/// Translates `key`, filling the `{ $name }` placeholders from `args`.
pub fn t_args(key: &str, args: &[(&str, &str)]) -> String {
    let mut fluent_args = FluentArgs::new();
    for (name, value) in args {
        fluent_args.set(*name, *value);
    }
    STATE.with_borrow(|s| {
        format(&s.current, key, &fluent_args)
            .or_else(|| format(&s.english, key, &fluent_args))
            .unwrap_or_else(|| key.to_owned())
    })
}

fn format(bundle: &Bundle, key: &str, args: &FluentArgs) -> Option<String> {
    let pattern = bundle.get_message(key)?.value()?;
    let mut errors = Vec::new();
    Some(
        bundle
            .format_pattern(pattern, Some(args), &mut errors)
            .into_owned(),
    )
}

/// Message keys defined by a language (for the parity tests).
#[cfg(test)]
fn keys(lang: Language) -> std::collections::BTreeSet<String> {
    lang.source()
        .lines()
        .filter(|l| !l.starts_with([' ', '#']) && l.contains(" = "))
        .filter_map(|l| l.split(" = ").next())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests;
