//! Accessibility settings of the look: text size, high contrast, and the WCAG contrast maths
//! the palette is checked with.

use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

#[cfg(test)]
use egui::Color32;
use serde::{Deserialize, Serialize};

/// Allowed text scales (1.0 = the design size).
pub const TEXT_SCALE_RANGE: RangeInclusive<f32> = 0.8..=2.0;

/// Look settings the user can change for readability.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    /// Multiplier of every text size (and of the minimum widget height).
    pub text_scale: f32,
    /// Stronger text and borders, thicker focus ring.
    pub high_contrast: bool,
    /// Light surfaces and dark text instead of the dark look.
    pub light: bool,
    /// Take light or dark from the operating system (`light` is then the fallback when the
    /// system does not say).
    pub follow_system: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            text_scale: 1.0,
            high_contrast: false,
            light: false,
            follow_system: false,
        }
    }
}

impl Appearance {
    /// The same settings with an out-of-range or non-finite scale brought back in range.
    pub fn clamped(self) -> Self {
        let scale = if self.text_scale.is_finite() {
            self.text_scale
                .clamp(*TEXT_SCALE_RANGE.start(), *TEXT_SCALE_RANGE.end())
        } else {
            1.0
        };
        Self {
            text_scale: scale,
            ..self
        }
    }

    /// The settings with `light` decided: the system's theme when `follow_system` is on and
    /// the system gave one, the stored choice otherwise.
    pub fn resolved(self, system: Option<egui::Theme>) -> Self {
        match (self.follow_system, system) {
            (true, Some(theme)) => Self {
                light: theme == egui::Theme::Light,
                ..self
            },
            _ => self,
        }
    }
}

// The look is process-wide (one window): free functions read it without threading a context
// through every drawing helper.
static HIGH_CONTRAST: AtomicBool = AtomicBool::new(false);
static LIGHT: AtomicBool = AtomicBool::new(false);
static TEXT_SCALE: AtomicU32 = AtomicU32::new(0x3f80_0000); // 1.0f32

pub(crate) fn install(appearance: Appearance) {
    let a = appearance.clamped();
    HIGH_CONTRAST.store(a.high_contrast, Ordering::Relaxed);
    LIGHT.store(a.light, Ordering::Relaxed);
    TEXT_SCALE.store(a.text_scale.to_bits(), Ordering::Relaxed);
}

/// `true` while the high-contrast look is on.
pub fn high_contrast() -> bool {
    HIGH_CONTRAST.load(Ordering::Relaxed)
}

/// `true` while the light look is on.
pub fn light() -> bool {
    LIGHT.load(Ordering::Relaxed)
}

/// `px` (a font size designed at scale 1.0) at the current text scale.
pub fn scaled(px: f32) -> f32 {
    px * f32::from_bits(TEXT_SCALE.load(Ordering::Relaxed))
}

#[cfg(test)]
fn linear(channel: u8) -> f32 {
    let c = f32::from(channel) / 255.0;
    if c <= 0.039_28 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG 2 relative luminance of an opaque colour.
#[cfg(test)]
pub fn luminance(c: Color32) -> f32 {
    0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
}

/// WCAG 2 contrast ratio between two opaque colours, from 1 (identical) to 21.
#[cfg(test)]
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[cfg(test)]
#[path = "appearance_tests.rs"]
mod tests;
