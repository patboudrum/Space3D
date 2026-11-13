//! Fog: a full-screen pass blended over the finished scene (`shaders/fog.wgsl`). It runs in the
//! second pass (see `flare.rs`), after the atmosphere halos and before the lens flares, and
//! reads the scene depth (and, for the light shafts, the shadow maps). With the fog off nothing is
//! drawn, so the image is unchanged.

use space3d_spacekit::FogParams;
use wgpu::{
    BlendState, ColorTargetState, ColorWrites, Device, FragmentState, MultisampleState,
    PipelineLayout, PrimitiveState, RenderPipeline, RenderPipelineDescriptor, VertexState,
};

use crate::viewport::COLOR_FORMAT;

/// What the shader needs for this frame: `fog` seen from a camera at altitude `eye_y`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct FogUniform {
    /// Linear colour of the haze.
    pub color: [f32; 3],
    /// Glow towards the key light.
    pub glow: f32,
    /// Density per unit of length at the camera's altitude.
    pub density: f32,
    /// One over the scale height.
    pub inv_height: f32,
    /// Share of the fog over the sky.
    pub sky: f32,
    /// Fog on.
    pub on: bool,
    /// Share of the glow that the key light's shadows block (0 = no light shafts).
    pub rays: f32,
}

impl FogUniform {
    /// The uniform for `fog` and a camera at altitude `eye_y` (worked out in `f64`: the
    /// camera-relative shader never sees the huge altitude itself).
    pub fn new(fog: &FogParams, eye_y: f64) -> Self {
        if !fog.enabled {
            return Self::default();
        }
        Self {
            color: fog.color,
            glow: fog.glow,
            density: fog.density_at(eye_y) as f32,
            inv_height: 1.0 / fog.height,
            sky: fog.sky,
            on: true,
            rays: fog.rays,
        }
    }

    /// The three `vec4` of the globals block (`fog0`, `fog1`, `fog2`).
    pub fn floats(&self) -> [f32; 12] {
        let [r, g, b] = self.color;
        [
            r,
            g,
            b,
            self.glow,
            self.density,
            self.inv_height,
            self.sky,
            f32::from(self.on),
            self.rays,
            0.0,
            0.0,
            0.0,
        ]
    }
}

/// The fog pipeline: premultiplied blending over the image, no depth attachment (the shader reads
/// the scene depth itself). Its layout uses the globals (group 0), the shadow maps (group 1, for
/// the light shafts) and the depth (group 3).
pub(crate) fn pipeline(
    device: &Device,
    module: &wgpu::ShaderModule,
    layout: &PipelineLayout,
) -> RenderPipeline {
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("fog"),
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
                blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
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
    fn an_off_fog_is_all_zero() {
        let off = FogUniform::new(&FogParams::default(), 3.0);
        assert_eq!(off.floats(), [0.0; 12]);
    }

    #[test]
    fn the_density_is_the_one_at_the_camera() {
        let fog = FogParams {
            enabled: true,
            visibility: 100.0,
            height: 10.0,
            base: 0.0,
            ..FogParams::default()
        };
        let low = FogUniform::new(&fog, 0.0);
        let high = FogUniform::new(&fog, 10.0);
        assert!((low.density - 3.912_023 / 100.0).abs() < 1e-6);
        assert!((high.density / low.density - (-1.0f32).exp()).abs() < 1e-5);
        assert!(low.on && low.floats()[7] == 1.0);
        // A camera at an absurd altitude gives a finite number, not NaN or infinity.
        for eye in [-1e12, 1e12] {
            assert!(FogUniform::new(&fog, eye).density.is_finite());
        }
    }
}
