//! The kinds of node and their parameters.

use serde::{Deserialize, Serialize};

use crate::curve::Curve;

/// Name of the source that reads the render's picture.
pub const IMAGE_SOURCE: &str = "image";

/// Names of the sources a render supplies: its picture, then the tracer's data passes
/// (depth in world units with alpha 0 where nothing is seen, normal in `-1..=1`, emission in
/// linear light, node identifier as one colour each, ambient occlusion as visibility).
pub const SOURCE_NAMES: [&str; 6] = ["image", "depth", "normal", "emission", "id", "ao"];

/// Whether a source `name` is one of the tracer's passes rather than the render's picture.
pub fn is_pass_source(name: &str) -> bool {
    name != IMAGE_SOURCE && SOURCE_NAMES.contains(&name)
}

/// How [`NodeKind::Mix`] combines its two inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlendMode {
    /// Plain crossfade (the factor is the share of the second input).
    Mix,
    /// Sum of both.
    Add,
    /// Product of both.
    Multiply,
    /// Inverse product of the inverses (the second input is clamped to `0..=1`).
    Screen,
}

impl BlendMode {
    /// Every mode, in the order of a list.
    pub const ALL: [BlendMode; 4] = [Self::Mix, Self::Add, Self::Multiply, Self::Screen];
}

/// The shape of a [`NodeKind::Glare`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GlareMode {
    /// A soft halo around the bright parts, the same in every direction.
    Bloom,
    /// Streaks along one or several directions (anamorphic flares, star filters).
    Streaks,
}

impl GlareMode {
    /// Every mode, in the order of a list.
    pub const ALL: [GlareMode; 2] = [Self::Bloom, Self::Streaks];
}

/// The most streak directions a glare draws.
pub const MAX_GLARE_DIRECTIONS: u32 = 4;

/// What a node does and its parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum NodeKind {
    /// An image supplied by the caller (the render, a pass) under this name.
    Source {
        /// Name the caller supplies the image under.
        name: String,
    },
    /// Multiplies the light by `2^stops`.
    Exposure {
        /// Exposure change in stops.
        stops: f32,
    },
    /// Moves every colour away from (or towards) its grey.
    Saturation {
        /// 0 = grey, 1 = unchanged, above 1 = more vivid.
        amount: f32,
    },
    /// Combines two images.
    Mix {
        /// How they are combined.
        mode: BlendMode,
        /// Strength of the effect: 0 = the first image alone.
        factor: f32,
    },
    /// Light spilling from the bright parts, added to the image.
    Glare {
        /// Halo or streaks.
        mode: GlareMode,
        /// Linear brightness above which light spills (a soft knee lies below it).
        threshold: f32,
        /// Strength of what is added.
        intensity: f32,
        /// Reach of the halo / length of the streaks, as a share of the image width.
        size: f32,
        /// Direction of the first streak in degrees, counter-clockwise from the right.
        angle: f32,
        /// Number of streaks, spread evenly over a half turn (`1..=`[`MAX_GLARE_DIRECTIONS`]).
        directions: u32,
        /// Linear colour of the light.
        tint: [f32; 3],
    },
    /// Tone curves: one for the three channels together, then one per channel.
    Curves {
        /// Applied to red, green and blue first.
        master: Curve,
        /// Then to red alone.
        red: Curve,
        /// Then to green alone.
        green: Curve,
        /// Then to blue alone.
        blue: Curve,
    },
    /// Tints the shadows and the highlights differently.
    SplitTone {
        /// Linear gain of the shadows (white = no tint).
        shadows: [f32; 3],
        /// Linear gain of the highlights (white = no tint).
        highlights: [f32; 3],
        /// Where shadows give way to highlights, `-1` (everything is highlight) to `1`.
        balance: f32,
        /// How much of the tint is applied: 0 = unchanged.
        strength: f32,
    },
    /// The result of the graph.
    Output,
}

impl NodeKind {
    /// A glare with the orange anamorphic streak of the retro look.
    pub fn glare() -> Self {
        Self::Glare {
            mode: GlareMode::Streaks,
            threshold: 1.0,
            intensity: 1.0,
            size: 0.25,
            angle: 0.0,
            directions: 1,
            tint: [1.0, 0.45, 0.12],
        }
    }

    /// Curves that change nothing, ready to be bent.
    pub fn curves() -> Self {
        Self::Curves {
            master: Curve::identity(),
            red: Curve::identity(),
            green: Curve::identity(),
            blue: Curve::identity(),
        }
    }

    /// A cool tint in the shadows and a warm one in the highlights.
    pub fn split_tone() -> Self {
        Self::SplitTone {
            shadows: [0.55, 0.85, 1.0],
            highlights: [1.0, 0.8, 0.55],
            balance: 0.0,
            strength: 1.0,
        }
    }

    /// How many images the node takes.
    pub fn input_count(&self) -> usize {
        match self {
            Self::Source { .. } => 0,
            Self::Exposure { .. }
            | Self::Saturation { .. }
            | Self::Glare { .. }
            | Self::Curves { .. }
            | Self::SplitTone { .. }
            | Self::Output => 1,
            Self::Mix { .. } => 2,
        }
    }
}
