//! The blend (with its optional mask) and the identifier mask.

use wgpu::Texture;

use super::Run;
use crate::gpu::params;
use crate::graph::NodeId;
use crate::kind::NodeKind;
use crate::mask::{BlendMode, MAX_MASK_SOFTNESS};

impl Run<'_> {
    /// The result of the mix or identifier mask `kind` on `inputs` (a mix reads the base, the
    /// layer and the mask; an identifier mask reads the identifier pass first).
    pub(crate) fn mask(&mut self, kind: &NodeKind, inputs: [Option<NodeId>; 3]) -> Texture {
        let pipelines = &self.compositor.mask;
        match *kind {
            NodeKind::Mix { mode, factor } => {
                let pipeline = pipelines.blend.clone();
                let mode = BlendMode::ALL.iter().position(|m| *m == mode).unwrap_or(0);
                let has_mask = if inputs[2].is_some() { 1.0 } else { 0.0 };
                let values = params([factor, mode as f32, has_mask]);
                let src_a = self.input(inputs[0]);
                let src_b = self.input(inputs[1]);
                // Without a mask the binding still needs an image: black, never read.
                let mask = self.input(inputs[2]);
                let out = self.dispatch_with(&pipeline, values, &src_a, &src_b, Some(&mask));
                for from in inputs {
                    self.release(from);
                }
                out
            }
            NodeKind::IdMask {
                id,
                softness,
                invert,
            } => {
                let pipeline = pipelines.id_mask.clone();
                let softness = softness.clamp(0.0, MAX_MASK_SOFTNESS);
                let values = params([id as f32, softness, if invert { 1.0 } else { 0.0 }]);
                self.pass(&pipeline, values, &inputs[..1])
            }
            _ => unreachable!("only mixes and identifier masks come here"),
        }
    }
}
