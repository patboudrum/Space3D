//! The kinds of node and their parameters.

use serde::{Deserialize, Serialize};

use crate::curve::Curve;
use crate::gradient::GradientShape;

/// Name of the source that reads the render's picture.
pub const IMAGE_SOURCE: &str = "image";

/// Names of the sources a render supplies: its picture, then the tracer's data passes
/// (depth in world units with alpha 0 where nothing is seen, normal in `-1..=1`, emission in
/// linear light, object identifier as three bytes (see [`decode_id`]), ambient occlusion as
/// visibility).
pub const SOURCE_NAMES: [&str; 6] = ["image", "depth", "normal", "emission", "id", "ao"];

/// Whether a source `name` is one of the tracer's passes rather than the render's picture.
pub fn is_pass_source(name: &str) -> bool {
    name != IMAGE_SOURCE && SOURCE_NAMES.contains(&name)
}

/// How [`NodeKind::Mix`] combines its two inputs (the first is the base, the second the layer
/// laid over it).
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
    /// The base minus the layer, never below black.
    Subtract,
    /// Distance between both, per channel.
    Difference,
    /// The darker of both, per channel.
    Darken,
    /// The lighter of both, per channel.
    Lighten,
    /// Multiplies the base's darks and screens its lights by the layer (clamped to `0..=1`);
    /// the light of the base beyond 1 is kept.
    Overlay,
    /// A gentle overlay: the layer lightens or darkens the base without clipping it (same
    /// clamping as [`Self::Overlay`]).
    SoftLight,
}

impl BlendMode {
    /// Every mode, in the order of a list. The order is also the shader's numbering: new modes
    /// go at the end.
    pub const ALL: [BlendMode; 10] = [
        Self::Mix,
        Self::Add,
        Self::Multiply,
        Self::Screen,
        Self::Subtract,
        Self::Difference,
        Self::Darken,
        Self::Lighten,
        Self::Overlay,
        Self::SoftLight,
    ];
}

/// The object identifier an identifier-pass pixel holds: one byte per colour channel (`k / 255`
/// stored as the channel), red the lowest. The pass is data, not a picture. 0 is "no object".
pub fn decode_id(rgb: [f32; 3]) -> u32 {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
    byte(rgb[0]) | (byte(rgb[1]) << 8) | (byte(rgb[2]) << 16)
}

/// The pixel of the identifier pass for object `id` (24 bits; see [`decode_id`]).
pub fn encode_id(id: u32) -> [f32; 3] {
    [id & 255, (id >> 8) & 255, (id >> 16) & 255].map(|byte| byte as f32 / 255.0)
}

/// The widest edge softening of a [`NodeKind::IdMask`], in pixels.
pub const MAX_MASK_SOFTNESS: f32 = 8.0;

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
    /// Combines two images; the third input, a mask, says where (white = everywhere, black =
    /// nowhere; the mask's luminance scales the factor). Without a mask it applies everywhere.
    Mix {
        /// How they are combined.
        mode: BlendMode,
        /// Strength of the effect: 0 = the first image alone.
        factor: f32,
    },
    /// A mask (white / black image) of the pixels showing one object, read from the identifier
    /// pass (a source node reading `id`). An empty input reads as identifier 0 everywhere.
    IdMask {
        /// The object's identifier (see [`decode_id`]); 0 selects what is no object (the sky).
        id: u32,
        /// Edge softening: the mask is the share of the pixels within this radius (in pixels)
        /// that show the object. 0 = hard, aliased edge.
        softness: f32,
        /// Swaps white and black.
        invert: bool,
    },
    /// An image made of a ramp between two colours (or, as a mask, from black to white). It
    /// reads no image; its size is the graph's.
    Gradient {
        /// Straight or from a centre.
        shape: GradientShape,
        /// Direction in which a linear ramp grows, in degrees, counter-clockwise from the right
        /// (0 = from left to right, 90 = from bottom to top). Unused by a radial one.
        angle: f32,
        /// Middle of the ramp (linear) or its origin (radial), as a share of the image size
        /// from the top-left corner.
        center: [f32; 2],
        /// Length of a linear ramp, or radius of a radial one, as a share of the image width
        /// (clamped to `MIN_GRADIENT_LENGTH..=MAX_GRADIENT_LENGTH`).
        length: f32,
        /// Linear colour where the ramp starts.
        start: [f32; 3],
        /// Linear colour where the ramp ends.
        end: [f32; 3],
        /// A grey mask (black at the start, white at the end) instead of the colours.
        mask: bool,
        /// Swaps the start and the end.
        invert: bool,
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
    /// A 3D colour lookup table read from a `.cube` file.
    Lut {
        /// Path of the `.cube` file; empty = no table yet (the image passes unchanged).
        path: String,
        /// How much of the table is applied: 0 = unchanged, 1 = the table alone.
        strength: f32,
    },
    /// Darkens (or lightens) the image towards its corners.
    Vignette {
        /// Stops lost at the corners (negative lightens them).
        strength: f32,
        /// Distance from the centre, as a share of the centre-to-corner distance, where the
        /// fall-off starts (0 = at the centre, 1 = nothing is darkened).
        radius: f32,
    },
    /// Colour fringes that grow towards the edges: red is pushed out, blue pulled in.
    ChromaticAberration {
        /// Shift of red and blue as a share of their distance from the centre (0.01 = 1 %).
        amount: f32,
    },
    /// Film grain: noise that scales with the light (black stays black).
    Grain {
        /// Peak variation of the light: 0.1 = every pixel gains or loses at most 10 %.
        amount: f32,
        /// Size of a grain in pixels.
        size: f32,
        /// Starting point of the noise: the same seed always gives the same grain.
        seed: u32,
    },
    /// Unsharp mask: adds back the difference between the image and a blurred copy.
    Sharpen {
        /// How much of the difference is added: 0 = unchanged.
        amount: f32,
        /// Standard deviation of the blur in pixels.
        radius: f32,
    },
    /// Depth of field: blurs what lies away from the focus distance. The second input is the
    /// depth pass (a source node reading `depth`); without it the image passes unchanged.
    DepthOfField {
        /// Distance (world units) that stays sharp.
        focus: f32,
        /// Blur radius in pixels of what is infinitely far (or nothing at all): a point at
        /// distance `d` blurs by `aperture * |d - focus| / d`, at most `aperture`.
        aperture: f32,
    },
    /// Fog that thickens with distance. The second input is the depth pass; without it the
    /// image passes unchanged.
    DepthFog {
        /// Linear colour of the fog.
        color: [f32; 3],
        /// Thickness: the light that survives `d` world units of fog is `exp(-density * d)`.
        density: f32,
        /// Distance (world units) before which there is no fog.
        start: f32,
        /// Share of the fog on what the depth pass does not see (the sky): 0 = clear, 1 = as
        /// if infinitely far.
        sky: f32,
    },
    /// The result of the graph.
    Output,
}

/// The widest blur radius of a [`NodeKind::Sharpen`], in pixels.
pub const MAX_SHARPEN_RADIUS: f32 = 4.0;

/// The widest blur radius of a [`NodeKind::DepthOfField`], in pixels.
pub const MAX_DOF_RADIUS: f32 = 24.0;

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

    /// A lookup table with no file chosen yet, at full strength.
    pub fn lut() -> Self {
        Self::Lut {
            path: String::new(),
            strength: 1.0,
        }
    }

    /// A soft vignette of two stops.
    pub fn vignette() -> Self {
        Self::Vignette {
            strength: 1.5,
            radius: 0.4,
        }
    }

    /// A small fringe.
    pub fn chromatic_aberration() -> Self {
        Self::ChromaticAberration { amount: 0.01 }
    }

    /// A light fine grain.
    pub fn grain() -> Self {
        Self::Grain {
            amount: 0.08,
            size: 1.0,
            seed: 1,
        }
    }

    /// A gentle sharpening.
    pub fn sharpen() -> Self {
        Self::Sharpen {
            amount: 0.6,
            radius: 1.5,
        }
    }

    /// A depth of field focused ten units away with a blur of eight pixels at infinity.
    pub fn depth_of_field() -> Self {
        Self::DepthOfField {
            focus: 10.0,
            aperture: 8.0,
        }
    }

    /// A pale blue haze that thickens slowly.
    pub fn depth_fog() -> Self {
        Self::DepthFog {
            color: [0.25, 0.4, 0.7],
            density: 0.02,
            start: 0.0,
            sky: 1.0,
        }
    }

    /// A hard-edged mask of object `id`.
    pub fn id_mask(id: u32) -> Self {
        Self::IdMask {
            id,
            softness: 0.0,
            invert: false,
        }
    }

    /// A left-to-right gradient from black to orange across the middle of the image.
    pub fn gradient() -> Self {
        Self::Gradient {
            shape: GradientShape::Linear,
            angle: 0.0,
            center: [0.5, 0.5],
            length: 1.0,
            start: [0.0, 0.0, 0.0],
            end: [1.0, 0.45, 0.12],
            mask: false,
            invert: false,
        }
    }

    /// How many images the node takes.
    pub fn input_count(&self) -> usize {
        match self {
            Self::Source { .. } | Self::Gradient { .. } => 0,
            Self::Exposure { .. }
            | Self::Saturation { .. }
            | Self::Glare { .. }
            | Self::Curves { .. }
            | Self::SplitTone { .. }
            | Self::Lut { .. }
            | Self::Vignette { .. }
            | Self::ChromaticAberration { .. }
            | Self::Grain { .. }
            | Self::Sharpen { .. }
            | Self::IdMask { .. }
            | Self::Output => 1,
            Self::DepthOfField { .. } | Self::DepthFog { .. } => 2,
            Self::Mix { .. } => 3,
        }
    }
}
