//! The kinds of node and their parameters.

use serde::{Deserialize, Serialize};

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
    /// The result of the graph.
    Output,
}

impl NodeKind {
    /// How many images the node takes.
    pub fn input_count(&self) -> usize {
        match self {
            Self::Source { .. } => 0,
            Self::Exposure { .. } | Self::Saturation { .. } | Self::Output => 1,
            Self::Mix { .. } => 2,
        }
    }
}
