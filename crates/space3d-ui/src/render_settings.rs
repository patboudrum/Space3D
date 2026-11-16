//! Settings of the path-traced render and of its denoising (part of the user settings file).

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

/// Image sizes offered for the render, in pixels.
pub const RENDER_SIZES: [[u32; 2]; 4] = [[640, 360], [960, 540], [1280, 720], [1920, 1080]];

/// Allowed samples per pixel.
pub const RENDER_SAMPLES: RangeInclusive<u32> = 1..=4096;

/// Allowed limit of the built-in filter, in samples per pixel.
pub const ATROUS_SAMPLES: RangeInclusive<u32> = 1..=256;

/// How the picture is cleaned of its noise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DenoiseMode {
    /// The raw samples.
    Off,
    /// Intel OIDN when it is installed, else the built-in filter.
    #[default]
    Auto,
    /// Intel OIDN only (the raw samples when it is not installed).
    Oidn,
    /// The built-in à-trous filter only.
    ATrous,
}

impl DenoiseMode {
    /// Every mode, in the order of the list.
    pub const ALL: [DenoiseMode; 4] = [Self::Off, Self::Auto, Self::Oidn, Self::ATrous];
}

/// What the render panel edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RenderSettings {
    /// Image size in pixels.
    pub size: [u32; 2],
    /// Samples per pixel to draw.
    pub samples: u32,
    /// The denoising filter.
    pub denoise: DenoiseMode,
    /// The built-in filter helps the first samples and then gets in the way of the picture's
    /// own detail: past this many samples per pixel the raw image is shown instead (OIDN is not
    /// concerned).
    pub atrous_samples: u32,
}

impl Default for RenderSettings {
    fn default() -> Self {
        Self {
            size: RENDER_SIZES[1],
            samples: 64,
            denoise: DenoiseMode::default(),
            atrous_samples: 4,
        }
    }
}

impl RenderSettings {
    /// The same settings with every value brought back into its range.
    pub fn clamped(mut self) -> Self {
        self.size = self.size.map(|s| s.clamp(16, 8192));
        self.samples = self
            .samples
            .clamp(*RENDER_SAMPLES.start(), *RENDER_SAMPLES.end());
        self.atrous_samples = self
            .atrous_samples
            .clamp(*ATROUS_SAMPLES.start(), *ATROUS_SAMPLES.end());
        self
    }

    /// Whether a picture denoised by the built-in filter at `samples` is shown, rather than the
    /// raw one.
    pub fn atrous_shown(&self, samples: u32) -> bool {
        samples <= self.atrous_samples
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn out_of_range_values_are_clamped() {
        let s = RenderSettings {
            size: [0, 100_000],
            samples: 0,
            denoise: DenoiseMode::Off,
            atrous_samples: 100_000,
        }
        .clamped();
        assert_eq!(s.size, [16, 8192]);
        assert_eq!(s.samples, 1);
        assert_eq!(s.atrous_samples, 256);
    }

    #[test]
    fn the_filter_is_shown_up_to_its_limit_only() {
        let s = RenderSettings::default();
        assert!(s.atrous_shown(s.atrous_samples));
        assert!(!s.atrous_shown(s.atrous_samples + 1));
    }
}
