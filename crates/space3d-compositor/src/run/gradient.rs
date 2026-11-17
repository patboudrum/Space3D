//! The gradient node: an image made of nothing but a ramp.

use wgpu::{ComputePipeline, Device, Texture};

use super::Run;
use crate::gpu::params;
use crate::gradient::{GradientShape, MAX_GRADIENT_LENGTH, MIN_GRADIENT_LENGTH};
use crate::kind::NodeKind;

/// The gradient's pipeline, on the usual layout (`shaders/gradient.wgsl`).
pub(crate) fn pipeline(device: &Device, layout: &wgpu::PipelineLayout) -> ComputePipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("gradient"),
        source: wgpu::ShaderSource::Wgsl(include_str!("../../../../shaders/gradient.wgsl").into()),
    });
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("gradient"),
        layout: Some(layout),
        module: &module,
        entry_point: Some("gradient"),
        compilation_options: Default::default(),
        cache: None,
    })
}

impl Run<'_> {
    /// The image of the gradient node `kind`.
    pub(crate) fn gradient(&mut self, kind: &NodeKind) -> Texture {
        let NodeKind::Gradient {
            shape,
            angle,
            center,
            length,
            start,
            end,
            mask,
            invert,
        } = *kind
        else {
            unreachable!("only gradients come here");
        };
        let pipeline = self.compositor.gradient.clone();
        let shape = GradientShape::ALL
            .iter()
            .position(|s| *s == shape)
            .unwrap_or(0);
        let radians = angle.to_radians();
        // Pixels have y pointing down: an angle counted counter-clockwise on screen flips it.
        let direction = [radians.cos(), -radians.sin()];
        let reach = length.clamp(MIN_GRADIENT_LENGTH, MAX_GRADIENT_LENGTH) * self.size[0] as f32;
        let flag = |on: bool| if on { 1.0 } else { 0.0 };
        let mut values = params([
            shape as f32,
            flag(mask),
            flag(invert),
            reach,
            center[0],
            center[1],
            direction[0],
            direction[1],
        ]);
        values[8..11].copy_from_slice(&start);
        values[12..15].copy_from_slice(&end);
        // No image is read: an empty input is the black texture.
        self.pass(&pipeline, values, &[None])
    }
}
