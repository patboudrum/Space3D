//! Depth of field: a full-screen gather blur of the finished scene (`shaders/dof.wgsl`) that
//! reads the scene colour and depth. It runs only when the lens asks for it; with it off the
//! scene is drawn straight into the visible target, so the image is unchanged.

use space3d_spacekit::{LensParams, MAX_COC_PIXELS};
use wgpu::{
    BindGroup, BindGroupLayout, ColorTargetState, ColorWrites, CommandEncoder, Device,
    FragmentState, LoadOp, MultisampleState, Operations, PipelineLayout, PrimitiveState,
    RenderPassColorAttachment, RenderPassDepthStencilAttachment, RenderPassDescriptor,
    RenderPipeline, RenderPipelineDescriptor, ShaderStages, StoreOp, TextureView, VertexState,
};

use crate::globals::LensUniform;
use crate::viewport::COLOR_FORMAT;

/// Largest blur, as a multiple of the blur at infinity: bounds the foreground blur so the
/// fixed number of taps still covers the disc.
const CAP_FACTOR: f32 = 3.0;

/// What the shader needs for this frame: `lens` focused for a camera `orbit_distance` from its
/// target, on an image `height_px` pixels tall.
pub(crate) fn lens_uniform(lens: &LensParams, orbit_distance: f64, height_px: f32) -> LensUniform {
    let focus = lens.focus_at(orbit_distance);
    let far_px = lens.coc_radius_far_px(focus, height_px);
    LensUniform {
        focus: focus as f32,
        far_px,
        cap_px: MAX_COC_PIXELS.min(far_px * CAP_FACTOR),
        dof: lens.dof,
    }
}

/// Layout of the bind group that shows the scene colour and depth to the pass (group 1).
pub(crate) fn layout(device: &Device) -> BindGroupLayout {
    let texture = |binding, sample_type| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("dof_layout"),
        entries: &[
            texture(0, wgpu::TextureSampleType::Float { filterable: false }),
            texture(1, wgpu::TextureSampleType::Depth),
        ],
    })
}

/// The bind group showing `color` and `depth` (a depth-only view) to the pass.
pub(crate) fn bind_group(
    device: &Device,
    layout: &BindGroupLayout,
    color: &TextureView,
    depth: &TextureView,
) -> BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("dof_bind"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(color),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(depth),
            },
        ],
    })
}

/// The blur pipeline: opaque full-screen triangle, no depth attachment.
pub(crate) fn pipeline(
    device: &Device,
    module: &wgpu::ShaderModule,
    layout: &PipelineLayout,
) -> RenderPipeline {
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("dof"),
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
                blend: None,
                write_mask: ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Blurs the scene (read through `scene`) into `out`.
pub(crate) fn encode(
    encoder: &mut CommandEncoder,
    pipeline: &RenderPipeline,
    globals: &BindGroup,
    scene: &BindGroup,
    out: &TextureView,
) {
    let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("dof_pass"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: out,
            depth_slice: None,
            resolve_target: None,
            ops: Operations {
                load: LoadOp::Clear(wgpu::Color::BLACK),
                store: StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, globals, &[]);
    pass.set_bind_group(1, scene, &[]);
    pass.draw(0..3, 0..1);
}

/// Draws the grid over the blurred image, depth-tested against the scene: it is an editing aid,
/// not part of the picture, so it stays sharp. (Without depth of field it is part of the main
/// pass.)
pub(crate) fn encode_grid(
    encoder: &mut CommandEncoder,
    grid: &RenderPipeline,
    globals: &BindGroup,
    out: &TextureView,
    depth: &TextureView,
) {
    let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("dof_grid_pass"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: out,
            depth_slice: None,
            resolve_target: None,
            ops: Operations {
                load: LoadOp::Load,
                store: StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(Operations {
                load: LoadOp::Load,
                store: StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(grid);
    pass.set_bind_group(0, globals, &[]);
    pass.draw(0..3, 0..1);
}

/// The end of a frame with depth of field: the blur of the scene (read through `scene`) into the
/// visible texture, then the grid on top (unless `grid` is off: it is already in the picture).
pub(crate) fn finish(
    encoder: &mut CommandEncoder,
    pipelines: &crate::pipelines::Pipelines,
    globals: &BindGroup,
    (target, scene): (&crate::target::Target, &BindGroup),
    grid: bool,
) {
    encode(encoder, &pipelines.dof, globals, scene, &target.color_view);
    if !grid {
        return;
    }
    encode_grid(
        encoder,
        &pipelines.grid,
        globals,
        &target.color_view,
        &target.depth_view,
    );
}
