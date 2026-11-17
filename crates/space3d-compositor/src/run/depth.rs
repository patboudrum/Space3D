//! The depth-driven nodes: depth of field and depth fog. Both read the depth pass as their
//! second input.

use wgpu::Texture;

use super::Run;
use crate::gpu::params;
use crate::graph::NodeId;
use crate::kind::{MAX_DOF_RADIUS, NodeKind};

impl Run<'_> {
    /// The image of `image` run through the depth node `kind`, reading the depth pass `depth`.
    /// A node whose depth input is empty leaves the image as it is (the shader is told so).
    pub(crate) fn depth(
        &mut self,
        kind: &NodeKind,
        image: Option<NodeId>,
        depth: Option<NodeId>,
    ) -> Texture {
        let has_depth = if depth.is_some() { 1.0 } else { 0.0 };
        let pipelines = &self.compositor.depth;
        match *kind {
            NodeKind::DepthOfField { focus, aperture } => {
                let pipeline = pipelines.dof.clone();
                let reach = aperture.clamp(0.0, MAX_DOF_RADIUS);
                // `focus` is kept away from 0 (the blur divides by the distance, not by it, but
                // a zero focus would blur everything alike).
                let values = params([focus.max(1e-6), reach, has_depth]);
                self.pass(&pipeline, values, &[image, depth])
            }
            NodeKind::DepthFog {
                color,
                density,
                start,
                sky,
            } => {
                let pipeline = pipelines.fog.clone();
                let values = params([
                    color[0],
                    color[1],
                    color[2],
                    density.max(0.0),
                    start.max(0.0),
                    sky.clamp(0.0, 1.0),
                    has_depth,
                ]);
                self.pass(&pipeline, values, &[image, depth])
            }
            _ => unreachable!("only depth nodes come here"),
        }
    }
}
