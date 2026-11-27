//! Helpers that build one render pipeline from a short description.

use wgpu::{
    BindGroupLayout, BlendState, BufferBindingType, ColorTargetState, ColorWrites, CompareFunction,
    DepthBiasState, DepthStencilState, Device, Face, FragmentState, FrontFace, MultisampleState,
    PrimitiveState, RenderPipeline, RenderPipelineDescriptor, ShaderStages, StencilState,
    VertexState,
};

use crate::mesh::OBJECT_SIZE;
use crate::viewport::{COLOR_FORMAT, DEPTH_FORMAT};

pub(super) fn uniform_layout(device: &Device, label: &str, dynamic: bool) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: BufferBindingType::Uniform,
                has_dynamic_offset: dynamic,
                min_binding_size: dynamic
                    .then(|| wgpu::BufferSize::new(OBJECT_SIZE))
                    .flatten(),
            },
            count: None,
        }],
    })
}

pub(super) struct Spec<'a> {
    pub(super) label: &'a str,
    pub(super) module: &'a wgpu::ShaderModule,
    pub(super) entries: (&'a str, &'a str),
    pub(super) layout: &'a wgpu::PipelineLayout,
    pub(super) vertex_buffers: &'a [Option<wgpu::VertexBufferLayout<'static>>],
    pub(super) depth_write: bool,
    pub(super) depth_compare: CompareFunction,
    pub(super) blend: Option<BlendState>,
    pub(super) cull: Option<Face>,
}

pub(super) fn build(device: &Device, spec: Spec) -> RenderPipeline {
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(spec.label),
        layout: Some(spec.layout),
        vertex: VertexState {
            module: spec.module,
            entry_point: Some(spec.entries.0),
            compilation_options: Default::default(),
            buffers: spec.vertex_buffers,
        },
        primitive: PrimitiveState {
            front_face: FrontFace::Ccw,
            cull_mode: spec.cull,
            ..Default::default()
        },
        depth_stencil: Some(DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(spec.depth_write),
            depth_compare: Some(spec.depth_compare),
            stencil: StencilState::default(),
            bias: DepthBiasState::default(),
        }),
        multisample: MultisampleState::default(),
        fragment: Some(FragmentState {
            module: spec.module,
            entry_point: Some(spec.entries.1),
            compilation_options: Default::default(),
            targets: &[Some(ColorTargetState {
                format: COLOR_FORMAT,
                blend: spec.blend,
                write_mask: ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}
