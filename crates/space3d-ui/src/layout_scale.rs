//! Side panels that grow with the text size.
//!
//! A dock split stores the fraction of the window given to its first child. Bigger text makes
//! the side panels (outliner, properties, library, log…) too narrow to read, so when the text
//! scale changes the lopsided splits are rescaled by the same ratio: the narrow side gets
//! `ratio` times its share, up to [`MAX_SIDE`] of its parent. The user's own drags are kept, as
//! only the *change* of scale is applied, never an absolute layout.

use egui_dock::{DockState, Node};

use crate::workspace::Panel;

/// A split whose narrow side is above this share is balanced, not a side panel: left alone.
const SIDE_LIMIT: f32 = 0.35;
/// A side panel never grows beyond this share of its parent (unless it already was wider).
const MAX_SIDE: f32 = 0.35;
/// A side panel never shrinks below this share of its parent.
const MIN_SIDE: f32 = 0.05;

/// The new fraction of a split after the text grew by `ratio` (1.0 = unchanged).
pub(crate) fn scaled_fraction(fraction: f32, ratio: f32) -> f32 {
    if !(fraction.is_finite() && ratio.is_finite() && ratio > 0.0) {
        return fraction;
    }
    let first_is_narrow = fraction <= 0.5;
    let side = if first_is_narrow {
        fraction
    } else {
        1.0 - fraction
    };
    if side > SIDE_LIMIT {
        return fraction;
    }
    let grown = (side * ratio)
        .min(MAX_SIDE.max(side))
        .max(MIN_SIDE.min(side));
    if first_is_narrow { grown } else { 1.0 - grown }
}

/// Rescales every lopsided split of `dock` for a text size `ratio` times bigger.
pub(crate) fn scale_side_panels(dock: &mut DockState<Panel>, ratio: f32) {
    for (_, node) in dock.iter_all_nodes_mut() {
        if let Node::Horizontal(split) | Node::Vertical(split) = node {
            split.fraction = scaled_fraction(split.fraction, ratio);
        }
    }
}

#[cfg(test)]
#[path = "layout_scale_tests.rs"]
mod tests;
