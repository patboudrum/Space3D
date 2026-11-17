//! Texts of the compositing panels.

use space3d_compositor::{BlendMode, GlareMode, GradientShape, Look, NodeKind};
use space3d_i18n::t;

/// A fixed text of the compositing panels in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompositeText {
    Empty,
    Busy,
    Reset,
    ResetHint,
    Looks,
    LooksHint,
    Stops,
    Amount,
    Mode,
    Factor,
    SourceName,
    Threshold,
    Intensity,
    Size,
    Angle,
    Directions,
    Tint,
    ChannelMaster,
    ChannelRed,
    ChannelGreen,
    ChannelBlue,
    CurveReset,
    CurveHint,
    Shadows,
    Highlights,
    Balance,
    Strength,
    LutFile,
    LutHint,
    Radius,
    Seed,
    EffectAmount,
    FocusDistance,
    Aperture,
    Color,
    Density,
    FogStart,
    FogSky,
    DepthHint,
    DepthHintLong,
    MaskObject,
    MaskSky,
    MaskSoftness,
    MaskInvert,
    MaskHint,
    MaskHintLong,
    GradientShape,
    GradientCenter,
    GradientLength,
    GradientStart,
    GradientEnd,
    GradientMask,
    GradientMaskHint,
    PaintFlatness,
    PaintHint,
    PaintFlatnessHint,
    MixHint,
    MixHintLong,
    Add,
    Delete,
    Cycle,
}

/// The text for `text`.
pub fn composite(text: CompositeText) -> String {
    t(match text {
        CompositeText::Empty => "composite-empty",
        CompositeText::Busy => "composite-busy",
        CompositeText::Reset => "composite-reset",
        CompositeText::ResetHint => "composite-reset-hint",
        CompositeText::Looks => "composite-looks",
        CompositeText::LooksHint => "composite-looks-hint",
        CompositeText::Stops => "composite-stops",
        CompositeText::Amount => "composite-amount",
        CompositeText::Mode => "composite-mode",
        CompositeText::Factor => "composite-factor",
        CompositeText::SourceName => "composite-source-name",
        CompositeText::Threshold => "composite-threshold",
        CompositeText::Intensity => "composite-intensity",
        CompositeText::Size => "composite-size",
        CompositeText::Angle => "composite-angle",
        CompositeText::Directions => "composite-directions",
        CompositeText::Tint => "composite-tint",
        CompositeText::ChannelMaster => "composite-channel-master",
        CompositeText::ChannelRed => "composite-channel-red",
        CompositeText::ChannelGreen => "composite-channel-green",
        CompositeText::ChannelBlue => "composite-channel-blue",
        CompositeText::CurveReset => "composite-curve-reset",
        CompositeText::CurveHint => "composite-curve-hint",
        CompositeText::Shadows => "composite-shadows",
        CompositeText::Highlights => "composite-highlights",
        CompositeText::Balance => "composite-balance",
        CompositeText::Strength => "composite-strength",
        CompositeText::LutFile => "composite-lut-file",
        CompositeText::LutHint => "composite-lut-hint",
        CompositeText::Radius => "composite-radius",
        CompositeText::Seed => "composite-seed",
        CompositeText::EffectAmount => "composite-effect-amount",
        CompositeText::FocusDistance => "composite-focus-distance",
        CompositeText::Aperture => "composite-aperture",
        CompositeText::Color => "composite-color",
        CompositeText::Density => "composite-density",
        CompositeText::FogStart => "composite-fog-start",
        CompositeText::FogSky => "composite-fog-sky",
        CompositeText::DepthHint => "composite-depth-hint",
        CompositeText::DepthHintLong => "composite-depth-hint-long",
        CompositeText::MaskObject => "composite-mask-object",
        CompositeText::MaskSky => "composite-mask-sky",
        CompositeText::MaskSoftness => "composite-mask-softness",
        CompositeText::MaskInvert => "composite-mask-invert",
        CompositeText::MaskHint => "composite-mask-hint",
        CompositeText::MaskHintLong => "composite-mask-hint-long",
        CompositeText::GradientShape => "composite-gradient-shape",
        CompositeText::GradientCenter => "composite-gradient-center",
        CompositeText::GradientLength => "composite-gradient-length",
        CompositeText::GradientStart => "composite-gradient-start",
        CompositeText::GradientEnd => "composite-gradient-end",
        CompositeText::GradientMask => "composite-gradient-mask",
        CompositeText::GradientMaskHint => "composite-gradient-mask-hint",
        CompositeText::PaintFlatness => "composite-paint-flatness",
        CompositeText::PaintHint => "composite-paint-hint",
        CompositeText::PaintFlatnessHint => "composite-paint-flatness-hint",
        CompositeText::MixHint => "composite-mix-hint",
        CompositeText::MixHintLong => "composite-mix-hint-long",
        CompositeText::Add => "composite-add",
        CompositeText::Delete => "composite-delete",
        CompositeText::Cycle => "composite-cycle",
    })
}

/// Title of a node.
pub fn composite_node(kind: &NodeKind) -> String {
    t(match kind {
        NodeKind::Source { .. } => "composite-node-source",
        NodeKind::Exposure { .. } => "composite-node-exposure",
        NodeKind::Saturation { .. } => "composite-node-saturation",
        NodeKind::Mix { .. } => "composite-node-mix",
        NodeKind::Glare { .. } => "composite-node-glare",
        NodeKind::Curves { .. } => "composite-node-curves",
        NodeKind::SplitTone { .. } => "composite-node-split-tone",
        NodeKind::Lut { .. } => "composite-node-lut",
        NodeKind::Vignette { .. } => "composite-node-vignette",
        NodeKind::ChromaticAberration { .. } => "composite-node-aberration",
        NodeKind::Grain { .. } => "composite-node-grain",
        NodeKind::Sharpen { .. } => "composite-node-sharpen",
        NodeKind::DepthOfField { .. } => "composite-node-dof",
        NodeKind::DepthFog { .. } => "composite-node-depth-fog",
        NodeKind::IdMask { .. } => "composite-node-mask",
        NodeKind::Gradient { .. } => "composite-node-gradient",
        NodeKind::Paint { .. } => "composite-node-paint",
        NodeKind::Output => "composite-node-output",
    })
}

/// Name of a compositing source in the list (an unknown name is shown as it is).
pub fn composite_source(name: &str) -> String {
    match name {
        "image" => t("composite-source-image"),
        "depth" => t("composite-source-depth"),
        "normal" => t("composite-source-normal"),
        "emission" => t("composite-source-emission"),
        "id" => t("composite-source-id"),
        "ao" => t("composite-source-ao"),
        other => other.to_owned(),
    }
}

/// Name of a blend mode in the list.
pub fn blend_mode(mode: BlendMode) -> String {
    t(match mode {
        BlendMode::Mix => "composite-blend-mix",
        BlendMode::Add => "composite-blend-add",
        BlendMode::Multiply => "composite-blend-multiply",
        BlendMode::Screen => "composite-blend-screen",
        BlendMode::Subtract => "composite-blend-subtract",
        BlendMode::Difference => "composite-blend-difference",
        BlendMode::Darken => "composite-blend-darken",
        BlendMode::Lighten => "composite-blend-lighten",
        BlendMode::Overlay => "composite-blend-overlay",
        BlendMode::SoftLight => "composite-blend-soft-light",
    })
}

/// Name of a glare mode in the list.
pub fn glare_mode(mode: GlareMode) -> String {
    t(match mode {
        GlareMode::Bloom => "composite-glare-bloom",
        GlareMode::Streaks => "composite-glare-streaks",
    })
}

/// Name of a gradient shape in the list.
pub fn gradient_shape(shape: GradientShape) -> String {
    t(match shape {
        GradientShape::Linear => "composite-gradient-linear",
        GradientShape::Radial => "composite-gradient-radial",
    })
}

/// Name of a look in the menu.
pub fn composite_look(look: Look) -> String {
    t(match look {
        Look::RetroBerkey => "composite-look-retro-berkey",
        Look::CinematicHardSurface => "composite-look-cinematic-hard-surface",
        Look::SunsetMegacity => "composite-look-sunset-megacity",
    })
}

/// What a look does, for its tooltip.
pub fn composite_look_hint(look: Look) -> String {
    t(match look {
        Look::RetroBerkey => "composite-look-retro-berkey-hint",
        Look::CinematicHardSurface => "composite-look-cinematic-hard-surface-hint",
        Look::SunsetMegacity => "composite-look-sunset-megacity-hint",
    })
}
