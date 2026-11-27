//! Texts of the Easy mode assistant.

use space3d_core::{EasyAmbience, EasyNames, EasyShip};
use space3d_i18n::t;

/// A text of the assistant in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EasyText {
    Title,
    Hint,
    StepShip,
    StepAmbience,
    StepRender,
    ShipHint,
    AmbienceHint,
    Render,
    RenderHint,
    Vary,
    VaryHint,
    ToAdvanced,
    ToAdvancedHint,
    Empty,
    Tab3d,
    TabImage,
    ModeEasy,
    ModeAdvanced,
    ModeHint,
}

/// The text for `text`.
pub fn easy(text: EasyText) -> String {
    t(match text {
        EasyText::Title => "easy-title",
        EasyText::Hint => "easy-hint",
        EasyText::StepShip => "easy-step-ship",
        EasyText::StepAmbience => "easy-step-ambience",
        EasyText::StepRender => "easy-step-render",
        EasyText::ShipHint => "easy-ship-hint",
        EasyText::AmbienceHint => "easy-ambience-hint",
        EasyText::Render => "easy-render",
        EasyText::RenderHint => "easy-render-hint",
        EasyText::Vary => "easy-vary",
        EasyText::VaryHint => "easy-vary-hint",
        EasyText::ToAdvanced => "easy-to-advanced",
        EasyText::ToAdvancedHint => "easy-to-advanced-hint",
        EasyText::Empty => "easy-empty",
        EasyText::Tab3d => "easy-tab-3d",
        EasyText::TabImage => "easy-tab-image",
        EasyText::ModeEasy => "mode-easy",
        EasyText::ModeAdvanced => "mode-advanced",
        EasyText::ModeHint => "mode-hint",
    })
}

/// Name of a ship style.
pub fn easy_ship(ship: EasyShip) -> String {
    t(&format!("easy-ship-{}", ship.id()))
}

/// Name of an ambience.
pub fn easy_ambience(ambience: EasyAmbience) -> String {
    t(&format!("easy-ambience-{}", ambience.id()))
}

/// Names of the objects an Easy scene creates.
pub fn easy_names() -> EasyNames {
    EasyNames {
        group: t("easy-group"),
        ship: super::generator_name("ship"),
        city: super::generator_name("city"),
        station: super::generator_name("station"),
        debris: super::generator_name("debris"),
        ground: t("easy-ground"),
        planet: t("easy-planet"),
        star: t("easy-star"),
        light: super::light_kind_name(space3d_core::LightKind::Sun),
        surfaces: super::surface_names(),
    }
}
