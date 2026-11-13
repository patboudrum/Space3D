//! Lens flares of the stars: a second pass over the finished image that adds light quads in
//! screen space (`shaders/star.wgsl`), reading the depth of the scene to know what hides each star.

use wgpu::{
    BindGroup, BindGroupLayout, BlendComponent, BlendFactor, BlendOperation, BlendState,
    ColorTargetState, ColorWrites, CommandEncoder, Device, FragmentState, LoadOp, MultisampleState,
    Operations, PrimitiveState, RenderPassColorAttachment, RenderPassDescriptor, RenderPipeline,
    RenderPipelineDescriptor, ShaderStages, StoreOp, TextureView, VertexState,
};

use crate::pipelines::Pipelines;
use crate::viewport::COLOR_FORMAT;

/// Elements drawn for a star besides its ghosts: glow, spikes and ring.
const BASE_ELEMENTS: u32 = 3;

/// Layout of the bind group that exposes the scene depth to the flare shaders (group 3).
pub(crate) fn depth_layout(device: &Device) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("flare_depth_layout"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        }],
    })
}

/// The bind group that shows `depth` (a depth-only view) to the flare shaders.
pub(crate) fn depth_bind_group(
    device: &Device,
    layout: &BindGroupLayout,
    depth: &TextureView,
) -> BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("flare_depth_bind"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(depth),
        }],
    })
}

/// The additive pipeline: no depth attachment (the shaders read the depth texture themselves).
pub(crate) fn pipeline(
    device: &Device,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
) -> RenderPipeline {
    let add = BlendComponent {
        src_factor: BlendFactor::One,
        dst_factor: BlendFactor::One,
        operation: BlendOperation::Add,
    };
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("flare"),
        layout: Some(layout),
        vertex: VertexState {
            module,
            entry_point: Some("vs_flare"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: PrimitiveState::default(),
        depth_stencil: None,
        multisample: MultisampleState::default(),
        fragment: Some(FragmentState {
            module,
            entry_point: Some("fs_flare"),
            compilation_options: Default::default(),
            targets: &[Some(ColorTargetState {
                format: COLOR_FORMAT,
                blend: Some(BlendState {
                    color: add,
                    alpha: add,
                }),
                write_mask: ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// One star to draw: its dynamic offset in the object slots and its flare settings.
pub(crate) struct FlareDraw {
    /// Byte offset of the object block.
    pub offset: u32,
    /// Strength of the flare (0 = glow only).
    pub flare: f32,
    /// Number of ghosts.
    pub ghosts: u32,
}

/// The bind groups the pass uses.
pub(crate) struct FlareBinds<'a> {
    pub globals: &'a BindGroup,
    pub objects: &'a BindGroup,
    pub materials: &'a BindGroup,
    pub depth: &'a BindGroup,
}

/// Adds the flares of `stars` onto `color`. Does nothing for an empty list.
pub(crate) fn encode(
    encoder: &mut CommandEncoder,
    color: &TextureView,
    pipelines: &Pipelines,
    binds: &FlareBinds,
    stars: &[FlareDraw],
) {
    if stars.is_empty() {
        return;
    }
    let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("flare_pass"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: color,
            depth_slice: None,
            resolve_target: None,
            ops: Operations {
                load: LoadOp::Load,
                store: StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(&pipelines.flare);
    pass.set_bind_group(0, binds.globals, &[]);
    pass.set_bind_group(2, binds.materials, &[]);
    pass.set_bind_group(3, binds.depth, &[]);
    for star in stars {
        let elements = if star.flare > 0.0 {
            BASE_ELEMENTS + star.ghosts
        } else {
            1
        };
        pass.set_bind_group(1, binds.objects, &[star.offset]);
        pass.draw(0..6, 0..elements);
    }
}
