//! The painting node: one pass of a generalised Kuwahara filter.

use wgpu::{ComputePipeline, Device, Texture};

use super::Run;
use crate::gpu::params;
use crate::graph::NodeId;
use crate::kind::NodeKind;
use crate::paint::{MAX_PAINT_FLATNESS, MAX_PAINT_RADIUS};

/// The painting's pipeline, on the usual layout (`shaders/paint.wgsl`).
pub(crate) fn pipeline(device: &Device, layout: &wgpu::PipelineLayout) -> ComputePipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("paint"),
        source: wgpu::ShaderSource::Wgsl(include_str!("../../../../shaders/paint.wgsl").into()),
    });
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("paint"),
        layout: Some(layout),
        module: &module,
        entry_point: Some("paint"),
        compilation_options: Default::default(),
        cache: None,
    })
}

impl Run<'_> {
    /// The image of `from` painted by the node `kind`.
    pub(crate) fn paint(&mut self, kind: &NodeKind, from: Option<NodeId>) -> Texture {
        let NodeKind::Paint {
            radius,
            flatness,
            strength,
        } = *kind
        else {
            unreachable!("only painting nodes come here");
        };
        let pipeline = self.compositor.paint.clone();
        let values = params([
            radius.clamp(0.0, MAX_PAINT_RADIUS),
            flatness.clamp(0.0, MAX_PAINT_FLATNESS),
            strength.clamp(0.0, 1.0),
        ]);
        self.pass(&pipeline, values, &[from])
    }
}
