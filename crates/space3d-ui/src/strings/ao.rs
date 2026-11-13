//! Texts of the Ambient occlusion section of the Properties panel.

use space3d_i18n::t;

/// A text of the Ambient occlusion section in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AoText {
    Title,
    Hint,
    Enabled,
    EnabledHint,
    Radius,
    RadiusHint,
    Intensity,
    IntensityHint,
    Quality,
    QualityHint,
    Reset,
}

/// The text for `text`.
pub fn ao(text: AoText) -> String {
    t(match text {
        AoText::Title => "ao-title",
        AoText::Hint => "ao-hint",
        AoText::Enabled => "ao-enabled",
        AoText::EnabledHint => "ao-enabled-hint",
        AoText::Radius => "ao-radius",
        AoText::RadiusHint => "ao-radius-hint",
        AoText::Intensity => "ao-intensity",
        AoText::IntensityHint => "ao-intensity-hint",
        AoText::Quality => "ao-quality",
        AoText::QualityHint => "ao-quality-hint",
        AoText::Reset => "ao-reset",
    })
}
