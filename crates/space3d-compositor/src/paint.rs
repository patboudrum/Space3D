//! The limits of the painting node.

/// The widest patch of a [`crate::NodeKind::Paint`], in pixels (the cost grows with its
/// square: a 12-pixel radius reads about 450 pixels for each one it paints).
pub const MAX_PAINT_RADIUS: f32 = 12.0;

/// The strictest flatness of a [`crate::NodeKind::Paint`].
pub const MAX_PAINT_FLATNESS: f32 = 16.0;
