//! Ambient occlusion: how open to the sky each visible point is, measured with rays.
//!
//! The viewport's AO is a screen-space estimate (ADR-0044); this one is traced, so it sees what
//! is off screen, behind other objects, or thinner than a pixel of the depth buffer. Same
//! conventions: 1 is open, 0 is closed, the background is open (white), the result is averaged
//! over jittered samples (edges are anti-aliased) and the occlusion has a world-space radius.

use crate::scene::{PtCamera, PtScene};
use crate::tracer::{PathTracer, PtError, Render, RenderOptions};

/// Smallest radius the pass uses, in scene units (a zero radius would see nothing).
const MIN_RADIUS: f32 = 1e-6;

/// What the occlusion pass measures.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AoOptions {
    /// How far a blocker still counts, in scene units: a point is as open as the share of the
    /// hemisphere above it that is free of geometry within this distance. Values below `1e-6`
    /// (and NaN) are taken as `1e-6`.
    pub radius: f32,
    /// The mean visibility is raised to this power (`1` = as measured, larger = darker
    /// creases), like the viewport's intensity.
    pub intensity: f32,
}

impl Default for AoOptions {
    fn default() -> Self {
        Self {
            radius: 1.0,
            intensity: 1.0,
        }
    }
}

impl PathTracer {
    /// Draws the occlusion pass: one value in `0..=1` per pixel, row by row from the top.
    /// `options.samples` is the number of rays per pixel (one per sample, each through a
    /// different point of the pixel); `bounces` does not matter; `tile` bounds each GPU job and
    /// does not change a pixel.
    pub fn ambient_occlusion(
        &self,
        scene: &PtScene,
        camera: &PtCamera,
        options: &RenderOptions,
        ao: &AoOptions,
    ) -> Result<Vec<f32>, PtError> {
        let mut render = self.begin(scene, camera, options)?;
        render.ao = [ao.radius.max(MIN_RADIUS), 0.0, 0.0, 0.0];
        render.run_ao(ao.intensity.max(0.0))
    }
}

impl Render {
    /// Draws every sample of every tile with the occlusion pipeline and reads the means back.
    fn run_ao(self, intensity: f32) -> Result<Vec<f32>, PtError> {
        let [w, h] = self.options.size;
        let side = self.options.tile.clamp(1, 4096);
        for sample in 0..self.options.samples {
            for ty in 0..self.tiles[1] {
                for tx in 0..self.tiles[0] {
                    let (x0, y0) = (tx * side, ty * side);
                    let rect = [x0, y0, side.min(w - x0), side.min(h - y0)];
                    self.dispatch(&self.pipelines.ao, rect, sample);
                }
            }
        }
        let raw = self.read_raw()?;
        Ok(raw
            .as_chunks::<12>()
            .0
            .iter()
            .map(|p| {
                // No sample (zero rays asked for) = nothing measured = open.
                let mean = if p[1] > 0.0 { p[0] / p[1] } else { 1.0 };
                mean.clamp(0.0, 1.0).powf(intensity)
            })
            .collect())
    }
}
