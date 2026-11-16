//! The lens and film nodes: vignette, chromatic aberration, grain and sharpening.

use wgpu::Texture;

use super::Run;
use crate::gpu::params;
use crate::graph::NodeId;
use crate::kind::{MAX_SHARPEN_RADIUS, NodeKind};

impl Run<'_> {
    /// The image of `from` run through the lens or film node `kind`.
    pub(crate) fn lens(&mut self, kind: &NodeKind, from: Option<NodeId>) -> Texture {
        let lens = &self.compositor.lens;
        match *kind {
            NodeKind::Vignette { strength, radius } => {
                let pipeline = lens.vignette.clone();
                self.pass(&pipeline, params([strength, radius]), &[from])
            }
            NodeKind::ChromaticAberration { amount } => {
                let pipeline = lens.aberration.clone();
                self.pass(&pipeline, params([amount]), &[from])
            }
            NodeKind::Grain { amount, size, seed } => {
                // The seed travels as a float: exact up to 2^24, wrapped beyond.
                let pipeline = lens.grain.clone();
                let seed = (seed & 0x00ff_ffff) as f32;
                self.pass(&pipeline, params([amount, size, seed]), &[from])
            }
            NodeKind::Sharpen { amount, radius } => self.sharpen(amount, radius, from),
            _ => unreachable!("only lens nodes come here"),
        }
    }

    /// Unsharp mask: a separable Gaussian blur, then the difference added back.
    fn sharpen(&mut self, amount: f32, radius: f32, from: Option<NodeId>) -> Texture {
        let image = self.input(from);
        let sigma = radius.clamp(0.0, MAX_SHARPEN_RADIUS);
        let blur = self.compositor.lens.blur.clone();
        let across = self.dispatch(&blur, params([1.0, 0.0, sigma]), &image, &image);
        let blurred = self.dispatch(&blur, params([0.0, 1.0, sigma]), &across, &across);
        self.recycle(across);
        let sharpen = self.compositor.lens.sharpen.clone();
        let out = self.dispatch(&sharpen, params([amount]), &image, &blurred);
        self.recycle(blurred);
        self.release(from);
        out
    }
}
