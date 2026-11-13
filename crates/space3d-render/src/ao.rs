//! Ambient occlusion: a full-screen pass that multiplies the finished scene by a visibility
//! (`shaders/ao.wgsl`). It runs first in the second pass (see `flare.rs`), before the halos and
//! the fog, and reads only the scene depth. With the occlusion off nothing is drawn, so the image
//! is unchanged.

use space3d_spacekit::AoParams;
use wgpu::{
    BlendComponent, BlendFactor, BlendOperation, BlendState, ColorTargetState, ColorWrites, Device,
    FragmentState, MultisampleState, PipelineLayout, PrimitiveState, RenderPipeline,
    RenderPipelineDescriptor, VertexState,
};

use crate::viewport::COLOR_FORMAT;

/// What the shader needs for this frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct AoUniform {
    /// Radius in scene units (already worked out from the zoom when automatic).
    pub radius: f32,
    /// Exponent applied to the visibility.
    pub intensity: f32,
    /// Quality level, `1..=3`.
    pub quality: f32,
    /// Occlusion on.
    pub on: bool,
}

impl AoUniform {
    /// The uniform for `ao` and a camera orbiting at `orbit_distance`.
    pub fn new(ao: &AoParams, orbit_distance: f64) -> Self {
        if !ao.enabled {
            return Self::default();
        }
        Self {
            radius: ao.reach(orbit_distance) as f32,
            intensity: ao.intensity,
            quality: ao.quality as f32,
            on: true,
        }
    }

    /// The `vec4` of the globals block (`ao0`).
    pub fn floats(&self) -> [f32; 4] {
        [
            f32::from(self.on),
            self.radius,
            self.intensity,
            self.quality,
        ]
    }
}

/// The occlusion pipeline: the image is multiplied by the shader's grey (`dst * src`, alpha kept),
/// no depth attachment. Its layout only uses the globals (group 0) and the depth (group 3).
pub(crate) fn pipeline(
    device: &Device,
    module: &wgpu::ShaderModule,
    layout: &PipelineLayout,
) -> RenderPipeline {
    let multiply = BlendComponent {
        src_factor: BlendFactor::Zero,
        dst_factor: BlendFactor::Src,
        operation: BlendOperation::Add,
    };
    let keep_alpha = BlendComponent {
        src_factor: BlendFactor::Zero,
        dst_factor: BlendFactor::One,
        operation: BlendOperation::Add,
    };
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("ao"),
        layout: Some(layout),
        vertex: VertexState {
            module,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: PrimitiveState::default(),
        depth_stencil: None,
        multisample: MultisampleState::default(),
        fragment: Some(FragmentState {
            module,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(ColorTargetState {
                format: COLOR_FORMAT,
                blend: Some(BlendState {
                    color: multiply,
                    alpha: keep_alpha,
                }),
                write_mask: ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_off_occlusion_is_all_zero() {
        assert_eq!(
            AoUniform::new(&AoParams::default(), 10.0).floats(),
            [0.0; 4]
        );
    }

    #[test]
    fn the_radius_is_the_one_at_the_zoom() {
        let auto = AoParams {
            enabled: true,
            ..AoParams::default()
        };
        let near = AoUniform::new(&auto, 10.0);
        let far = AoUniform::new(&auto, 1000.0);
        assert!((far.radius / near.radius - 100.0).abs() < 1e-3);
        let fixed = AoParams {
            radius: 2.0,
            ..auto
        };
        assert_eq!(AoUniform::new(&fixed, 10.0).radius, 2.0);
        assert_eq!(AoUniform::new(&fixed, 10.0).floats()[0], 1.0);
    }
}
