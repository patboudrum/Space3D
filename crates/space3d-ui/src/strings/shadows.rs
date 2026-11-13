//! Texts of the Shadows section of the Properties panel.

use space3d_i18n::t;

/// A text of the Shadows section in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadowText {
    Title,
    Hint,
    Enabled,
    EnabledHint,
    Resolution,
    ResolutionHint,
    Cascades,
    CascadesHint,
    Distance,
    DistanceHint,
    Strength,
    StrengthHint,
    Softness,
    SoftnessHint,
    Bias,
    BiasHint,
    Reset,
}

/// The text for `text`.
pub fn shadows(text: ShadowText) -> String {
    t(match text {
        ShadowText::Title => "shadow-title",
        ShadowText::Hint => "shadow-hint",
        ShadowText::Enabled => "shadow-enabled",
        ShadowText::EnabledHint => "shadow-enabled-hint",
        ShadowText::Resolution => "shadow-resolution",
        ShadowText::ResolutionHint => "shadow-resolution-hint",
        ShadowText::Cascades => "shadow-cascades",
        ShadowText::CascadesHint => "shadow-cascades-hint",
        ShadowText::Distance => "shadow-distance",
        ShadowText::DistanceHint => "shadow-distance-hint",
        ShadowText::Strength => "shadow-strength",
        ShadowText::StrengthHint => "shadow-strength-hint",
        ShadowText::Softness => "shadow-softness",
        ShadowText::SoftnessHint => "shadow-softness-hint",
        ShadowText::Bias => "shadow-bias",
        ShadowText::BiasHint => "shadow-bias-hint",
        ShadowText::Reset => "shadow-reset",
    })
}
