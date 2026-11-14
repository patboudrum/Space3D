//! Post-processing of the real-time viewport: the bloom that makes bright areas glow and the
//! temporal anti-aliasing (TAA) that steadies edges and the grain of the other screen-space
//! passes. Plain data and the maths the renderer and the tests share.

use thiserror::Error;

/// Largest bloom intensity (a factor on the glow added to the picture).
pub const MAX_BLOOM_INTENSITY: f32 = 4.0;
/// Largest share of the history the TAA keeps (1 would freeze the picture).
pub const MAX_TAA_FEEDBACK: f32 = 0.95;

/// Why a [`PostParams`] was refused.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PostError {
    /// A number is NaN, infinite or outside its range (the field name is given).
    #[error("post-processing parameter `{0}` is out of range")]
    OutOfRange(&'static str),
}

/// The post-processing of a scene: plain data, edited through an undo-able command.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PostParams {
    /// Bloom on. Off, nothing is drawn for it.
    pub bloom: bool,
    /// Brightness (`0..=1`, linear) from which a pixel starts to glow.
    pub bloom_threshold: f32,
    /// Strength of the glow, `0..=4`.
    pub bloom_intensity: f32,
    /// How far the glow spreads, `0..=1` (0 = tight halo, 1 = veil over a large part of the view).
    pub bloom_radius: f32,
    /// Temporal anti-aliasing on. Off, the picture is exactly the one without it.
    pub taa: bool,
    /// Share of the previous images kept, `0..=0.95` (more = steadier, but trails behind motion).
    pub taa_feedback: f32,
}

impl Default for PostParams {
    /// Everything off; a threshold just under white, a moderate glow, medium spread and history.
    fn default() -> Self {
        Self {
            bloom: false,
            bloom_threshold: 0.8,
            bloom_intensity: 0.5,
            bloom_radius: 0.5,
            taa: false,
            taa_feedback: 0.9,
        }
    }
}

impl PostParams {
    /// Checks every number: finite and inside its documented range.
    pub fn validate(&self) -> Result<(), PostError> {
        let in_range = |v: f32, hi: f32| v.is_finite() && (0.0..=hi).contains(&v);
        let checks = [
            ("bloom_threshold", in_range(self.bloom_threshold, 1.0)),
            (
                "bloom_intensity",
                in_range(self.bloom_intensity, MAX_BLOOM_INTENSITY),
            ),
            ("bloom_radius", in_range(self.bloom_radius, 1.0)),
            (
                "taa_feedback",
                in_range(self.taa_feedback, MAX_TAA_FEEDBACK),
            ),
        ];
        match checks.iter().find(|(_, ok)| !ok) {
            Some((name, _)) => Err(PostError::OutOfRange(name)),
            None => Ok(()),
        }
    }

    /// The weight of each bloom level in the next larger one (`0.2..=0.95`): the geometric ratio
    /// of the glow's tail, so it is what the radius sets.
    pub fn bloom_spread(&self) -> f32 {
        0.2 + 0.75 * self.bloom_radius
    }
}

/// Offset of the TAA's sample in the pixel for `frame`, in pixels (`-0.5..0.5` on each axis): a
/// Halton (2, 3) sequence over 8 positions.
pub fn taa_jitter(frame: u32) -> [f32; 2] {
    let i = frame % 8 + 1;
    [halton(i, 2) - 0.5, halton(i, 3) - 0.5]
}

fn halton(mut index: u32, base: u32) -> f32 {
    let (mut result, mut f) = (0.0, 1.0);
    while index > 0 {
        f /= base as f32;
        result += f * (index % base) as f32;
        index /= base;
    }
    result
}
