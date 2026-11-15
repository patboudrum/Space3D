//! Texts of the local volumes of haze and of their Properties section.

use space3d_core::VolumeShape;
use space3d_i18n::t;

/// A text of the Volume section in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeText {
    Title,
    Hint,
    Shape,
    Color,
    ColorHint,
    Density,
    DensityHint,
    Glow,
    GlowHint,
    Edge,
    EdgeHint,
    Noise,
    NoiseHint,
    NoiseScale,
    NoiseScaleHint,
    NoiseOctaves,
    NoiseOctavesHint,
    NoiseSeed,
    NoiseSeedHint,
}

/// The text for `text`.
pub fn volume(text: VolumeText) -> String {
    t(match text {
        VolumeText::Title => "volume-title",
        VolumeText::Hint => "volume-hint",
        VolumeText::Shape => "volume-shape",
        VolumeText::Color => "volume-color",
        VolumeText::ColorHint => "volume-color-hint",
        VolumeText::Density => "volume-density",
        VolumeText::DensityHint => "volume-density-hint",
        VolumeText::Glow => "volume-glow",
        VolumeText::GlowHint => "volume-glow-hint",
        VolumeText::Edge => "volume-edge",
        VolumeText::EdgeHint => "volume-edge-hint",
        VolumeText::Noise => "volume-noise",
        VolumeText::NoiseHint => "volume-noise-hint",
        VolumeText::NoiseScale => "volume-noise-scale",
        VolumeText::NoiseScaleHint => "volume-noise-scale-hint",
        VolumeText::NoiseOctaves => "volume-noise-octaves",
        VolumeText::NoiseOctavesHint => "volume-noise-octaves-hint",
        VolumeText::NoiseSeed => "volume-noise-seed",
        VolumeText::NoiseSeedHint => "volume-noise-seed-hint",
    })
}

/// Menu entry and default node name of a volume.
pub fn volume_shape_name(shape: VolumeShape) -> String {
    t(&format!("volume-shape-{}", shape.id()))
}
