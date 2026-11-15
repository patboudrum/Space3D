//! The pipelines of the data passes (normal, ID, emission, and the depth that comes with them) and
//! the occlusion pass. They draw the geometry of the picture with `shaders/aov.wgsl` into an
//! 8-bit target that the shader encodes itself, and the occlusion shader over white.

use wgpu::{
    BlendState, ColorTargetState, ColorWrites, CommandEncoder, CompareFunction, DepthBiasState,
    DepthStencilState, Device, FragmentState, FrontFace, LoadOp, MultisampleState, Operations,
    PipelineLayout, PrimitiveState, RenderPassColorAttachment, RenderPassDescriptor,
    RenderPipeline, RenderPipelineDescriptor, ShaderModule, StencilState, StoreOp, TextureView,
    VertexBufferLayout, VertexState,
};

use crate::flare::{self, FlareBinds, Overlays};
use crate::instances::INSTANCE_LAYOUT;
use crate::mesh::VERTEX_LAYOUT;
use crate::pipelines::Pipelines;
use crate::viewport::{DEPTH_FORMAT, DISPLAY_FORMAT};

/// The pipelines of the data passes, one per kind of object.
pub(crate) struct AovPipelines {
    pub mesh: RenderPipeline,
    pub instanced: RenderPipeline,
    pub planet: RenderPipeline,
    pub star: RenderPipeline,
    pub ring: RenderPipeline,
}

impl AovPipelines {
    /// Builds them from the mesh module (which holds `aov.wgsl`).
    pub fn new(device: &Device, module: &ShaderModule, layout: &PipelineLayout) -> Self {
        let build =
            |label: &str, vs: &str, fs: &str, buffers: &[Option<VertexBufferLayout<'static>>]| {
                device.create_render_pipeline(&RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(layout),
                    vertex: VertexState {
                        module,
                        entry_point: Some(vs),
                        compilation_options: Default::default(),
                        buffers,
                    },
                    primitive: PrimitiveState {
                        front_face: FrontFace::Ccw,
                        cull_mode: None,
                        ..Default::default()
                    },
                    depth_stencil: Some(DepthStencilState {
                        format: DEPTH_FORMAT,
                        depth_write_enabled: Some(true),
                        depth_compare: Some(CompareFunction::Greater),
                        stencil: StencilState::default(),
                        bias: DepthBiasState::default(),
                    }),
                    multisample: MultisampleState::default(),
                    fragment: Some(FragmentState {
                        module,
                        entry_point: Some(fs),
                        compilation_options: Default::default(),
                        targets: &[Some(ColorTargetState {
                            format: DISPLAY_FORMAT,
                            blend: Some(BlendState::REPLACE),
                            write_mask: ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: None,
                })
            };
        Self {
            mesh: build("aov_mesh", "vs_main", "fs_aov", &[Some(VERTEX_LAYOUT)]),
            instanced: build(
                "aov_instanced",
                "vs_instanced",
                "fs_aov",
                &[Some(VERTEX_LAYOUT), Some(INSTANCE_LAYOUT)],
            ),
            planet: build("aov_planet", "vs_sphere", "fs_aov_planet", &[]),
            star: build("aov_star", "vs_sphere", "fs_aov_star", &[]),
            ring: build("aov_ring", "vs_ring", "fs_aov_ring", &[]),
        }
    }
}

/// The occlusion pass: `color` is cleared to white and the occlusion multiplied over it, from the
/// depth of the geometry that was just drawn.
pub(crate) fn occlusion(
    encoder: &mut CommandEncoder,
    color: &TextureView,
    pipelines: &Pipelines,
    binds: &FlareBinds,
) {
    drop(encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("occlusion_clear"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: color,
            depth_slice: None,
            resolve_target: None,
            ops: Operations {
                load: LoadOp::Clear(wgpu::Color::WHITE),
                store: StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    }));
    let overlays = Overlays {
        ao: true,
        ..Overlays::default()
    };
    flare::encode(encoder, color, pipelines, binds, &[], &[], overlays);
}
