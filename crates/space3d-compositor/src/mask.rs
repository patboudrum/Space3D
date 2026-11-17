//! What the mask and mix nodes share: the blend modes and the object identifiers.

use serde::{Deserialize, Serialize};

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
