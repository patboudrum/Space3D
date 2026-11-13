//! Texts of the World section of the Properties panel.

use space3d_i18n::t;

/// A World-section text in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldText {
    Title,
    Hint,
    Seed,
    SeedHint,
    Reroll,
    RerollHint,
    Reset,
    ResetHint,
    StarDensity,
    StarBrightness,
    NebulaAmount,
    NebulaScale,
    NebulaGlow,
    Palette,
    PaletteHint,
    Light,
    LightHint,
}

/// The text for `text`.
pub fn world(text: WorldText) -> String {
    t(match text {
        WorldText::Title => "world-title",
        WorldText::Hint => "world-hint",
        WorldText::Seed => "world-seed",
        WorldText::SeedHint => "world-seed-hint",
        WorldText::Reroll => "world-reroll",
        WorldText::RerollHint => "world-reroll-hint",
        WorldText::Reset => "world-reset",
        WorldText::ResetHint => "world-reset-hint",
        WorldText::StarDensity => "world-star-density",
        WorldText::StarBrightness => "world-star-brightness",
        WorldText::NebulaAmount => "world-nebula-amount",
        WorldText::NebulaScale => "world-nebula-scale",
        WorldText::NebulaGlow => "world-nebula-glow",
        WorldText::Palette => "world-palette",
        WorldText::PaletteHint => "world-palette-hint",
        WorldText::Light => "world-light",
        WorldText::LightHint => "world-light-hint",
    })
}
