//! Texts of planets and of the Planet section of the Properties panel.

use space3d_core::PlanetKind;
use space3d_i18n::t;

/// A Planet-section text in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanetText {
    Title,
    Hint,
    Kind,
    KindHint,
    Seed,
    SeedHint,
    Reroll,
    RerollHint,
    Scale,
    ScaleHint,
    Caps,
    CapsHint,
    Palette,
    Atmosphere,
    AtmosphereHint,
    AtmosphereColour,
    Clouds,
    CloudsHint,
    CityLights,
    CityLightsHint,
    Ring,
    RingHint,
    RingInner,
    RingOuter,
    RingRadiusHint,
    RingColour,
}

/// The text for `text`.
pub fn planet(text: PlanetText) -> String {
    t(match text {
        PlanetText::Title => "planet-title",
        PlanetText::Hint => "planet-hint",
        PlanetText::Kind => "planet-kind",
        PlanetText::KindHint => "planet-kind-hint",
        PlanetText::Seed => "planet-seed",
        PlanetText::SeedHint => "planet-seed-hint",
        PlanetText::Reroll => "planet-reroll",
        PlanetText::RerollHint => "planet-reroll-hint",
        PlanetText::Scale => "planet-scale",
        PlanetText::ScaleHint => "planet-scale-hint",
        PlanetText::Caps => "planet-caps",
        PlanetText::CapsHint => "planet-caps-hint",
        PlanetText::Palette => "planet-palette",
        PlanetText::Atmosphere => "planet-atmosphere",
        PlanetText::AtmosphereHint => "planet-atmosphere-hint",
        PlanetText::AtmosphereColour => "planet-atmosphere-colour",
        PlanetText::Clouds => "planet-clouds",
        PlanetText::CloudsHint => "planet-clouds-hint",
        PlanetText::CityLights => "planet-city-lights",
        PlanetText::CityLightsHint => "planet-city-lights-hint",
        PlanetText::Ring => "planet-ring",
        PlanetText::RingHint => "planet-ring-hint",
        PlanetText::RingInner => "planet-ring-inner",
        PlanetText::RingOuter => "planet-ring-outer",
        PlanetText::RingRadiusHint => "planet-ring-radius-hint",
        PlanetText::RingColour => "planet-ring-colour",
    })
}

/// Menu entry and default node name of a planet kind.
pub fn planet_kind_name(kind: PlanetKind) -> String {
    t(&format!("planet-kind-{}", kind.id()))
}

/// Label of the relief field, which means something else for each kind.
pub fn planet_relief(kind: PlanetKind) -> String {
    t(&format!("planet-relief-{}", kind.id()))
}

/// Label of the coverage field (oceans, storms or cracks).
pub fn planet_coverage(kind: PlanetKind) -> String {
    t(&format!("planet-coverage-{}", kind.id()))
}

/// What the three colours of a planet kind are.
pub fn planet_palette_hint(kind: PlanetKind) -> String {
    t(&format!("planet-palette-{}", kind.id()))
}
