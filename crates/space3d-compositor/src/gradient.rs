//! The shape of a gradient node and its limits.

use serde::{Deserialize, Serialize};

/// The shape of a [`crate::NodeKind::Gradient`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GradientShape {
    /// A straight ramp across the image, along a direction.
    Linear,
    /// A ramp that grows from the centre outwards, the same in every direction.
    Radial,
}

impl GradientShape {
    /// Every shape, in the order of a list. The order is also the shader's numbering.
    pub const ALL: [GradientShape; 2] = [Self::Linear, Self::Radial];
}

/// The longest ramp of a gradient, as a share of the image width.
pub const MAX_GRADIENT_LENGTH: f32 = 4.0;

/// The shortest ramp of a gradient, as a share of the image width (a shorter one would only
/// be a hard edge).
pub const MIN_GRADIENT_LENGTH: f32 = 0.001;
