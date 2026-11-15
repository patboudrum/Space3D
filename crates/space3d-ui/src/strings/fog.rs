//! Texts of the Fog section of the Properties panel.

use space3d_i18n::t;

/// A text of the Fog section in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FogText {
    Title,
    Hint,
    Enabled,
    EnabledHint,
    Color,
    Visibility,
    VisibilityHint,
    Height,
    HeightHint,
    Base,
    BaseHint,
    Glow,
    GlowHint,
    Sky,
    SkyHint,
    Rays,
    RaysHint,
    Noise,
    NoiseHint,
    NoiseScale,
    NoiseScaleHint,
    NoiseOctaves,
    NoiseOctavesHint,
    NoiseSeed,
    NoiseSeedHint,
    Reset,
}

/// The text for `text`.
pub fn fog(text: FogText) -> String {
    t(match text {
        FogText::Title => "fog-title",
        FogText::Hint => "fog-hint",
        FogText::Enabled => "fog-enabled",
        FogText::EnabledHint => "fog-enabled-hint",
        FogText::Color => "fog-color",
        FogText::Visibility => "fog-visibility",
        FogText::VisibilityHint => "fog-visibility-hint",
        FogText::Height => "fog-height",
        FogText::HeightHint => "fog-height-hint",
        FogText::Base => "fog-base",
        FogText::BaseHint => "fog-base-hint",
        FogText::Glow => "fog-glow",
        FogText::GlowHint => "fog-glow-hint",
        FogText::Sky => "fog-sky",
        FogText::SkyHint => "fog-sky-hint",
        FogText::Rays => "fog-rays",
        FogText::RaysHint => "fog-rays-hint",
        FogText::Noise => "fog-noise",
        FogText::NoiseHint => "fog-noise-hint",
        FogText::NoiseScale => "fog-noise-scale",
        FogText::NoiseScaleHint => "fog-noise-scale-hint",
        FogText::NoiseOctaves => "fog-noise-octaves",
        FogText::NoiseOctavesHint => "fog-noise-octaves-hint",
        FogText::NoiseSeed => "fog-noise-seed",
        FogText::NoiseSeedHint => "fog-noise-seed-hint",
        FogText::Reset => "fog-reset",
    })
}
