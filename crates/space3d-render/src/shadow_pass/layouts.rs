//! The bind group layouts of the shadow maps and the depth-only pipelines that fill them.

use wgpu::{
    BindGroupLayout, CompareFunction, DepthBiasState, DepthStencilState, Device, PrimitiveState,
    RenderPipeline, RenderPipelineDescriptor, ShaderStages, StencilState, TextureViewDimension,
    VertexState,
};

use crate::instances::INSTANCE_LAYOUT;
use crate::mesh::VERTEX_LAYOUT;
use crate::viewport::DEPTH_FORMAT;

/// Layout of the group the lit pipelines read the maps from (group 3): the cascades' array, the
/// comparison sampler and the array of the lamps' maps.
pub(crate) fn map_layout(device: &Device) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("shadow_map_layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                count: None,
            },
            // The maps of the scene lamps (`lamp_shadow.rs`).
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            },
        ],
    })
}

/// Layout of a cascade's matrix (group 0 of the depth-only pipelines).
pub(crate) fn matrix_layout(device: &Device) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("shadow_matrix_layout"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(64),
            },
            count: None,
        }],
    })
}

/// The depth-only pipelines: plain meshes and instanced ones. No culling (planes cast too) and
/// no fragment stage; the "nearest to the light wins" test is reversed-Z like the main pass.
pub(crate) fn pipelines(
    device: &Device,
    layout: &wgpu::PipelineLayout,
) -> (RenderPipeline, RenderPipeline) {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("shadow"),
        source: wgpu::ShaderSource::Wgsl(include_str!("../../../../shaders/shadow.wgsl").into()),
    });
    let build =
        |label: &str, entry: &str, buffers: &[Option<wgpu::VertexBufferLayout<'static>>]| {
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: VertexState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: PrimitiveState::default(),
                depth_stencil: Some(DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(CompareFunction::Greater),
                    stencil: StencilState::default(),
                    bias: DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: None,
                multiview_mask: None,
                cache: None,
            })
        };
    (
        build("shadow", "vs_shadow", &[Some(VERTEX_LAYOUT)]),
        build(
            "shadow_instanced",
            "vs_shadow_instanced",
            &[Some(VERTEX_LAYOUT), Some(INSTANCE_LAYOUT)],
        ),
    )
}
