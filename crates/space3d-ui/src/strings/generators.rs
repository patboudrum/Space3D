//! Texts of generators and of the Generator section of the Properties panel.
//!
//! The names of generators, parameters and options are looked up by convention from the ids of
//! the schema (see `space3d_gen::ParamDef::label_key`), so adding a generator only means adding
//! its keys to the `.ftl` files; a test checks that none is missing.

use space3d_core::{ParamDef, Preset, Surface};
use space3d_i18n::{t, t_args};

/// A Generator-section text in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenText {
    Title,
    Hint,
    Style,
    StyleHint,
    Seed,
    SeedHint,
    Reroll,
    RerollHint,
    LockHint,
}

/// The text for `text`.
pub fn generator_text(text: GenText) -> String {
    t(match text {
        GenText::Title => "gen-title",
        GenText::Hint => "gen-hint",
        GenText::Style => "gen-style",
        GenText::StyleHint => "gen-style-hint",
        GenText::Seed => "gen-seed",
        GenText::SeedHint => "gen-seed-hint",
        GenText::Reroll => "gen-reroll",
        GenText::RerollHint => "gen-reroll-hint",
        GenText::LockHint => "gen-lock-hint",
    })
}

/// Menu entry and default node name of generator `id`.
pub fn generator_name(id: &str) -> String {
    t(&format!("gen-{id}"))
}

/// Names for the materials a generator's surface labels turn into (see
/// `GeneratedMesh::named`).
pub fn surface_names() -> Vec<(Surface, String)> {
    Surface::ALL
        .iter()
        .map(|&s| (s, t(&format!("surface-{}", s.id()))))
        .collect()
}

/// Label of a parameter of generator `generator`.
pub fn param_label(generator: &str, def: &ParamDef) -> String {
    t(&def.label_key(generator))
}

/// Label of one option of a choice parameter.
pub fn option_label(generator: &str, def: &ParamDef, option: &str) -> String {
    t(&def.option_key(generator, option))
}

/// Shown instead of the section when the recipe names a generator this build lacks.
pub fn unknown_generator(id: &str) -> String {
    t_args("gen-unknown", &[("id", id)])
}

/// Name of a style preset.
pub fn preset_label(preset: &Preset) -> String {
    t(&preset.label_key())
}
