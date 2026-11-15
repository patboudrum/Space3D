//! The second pass over the finished image, which reads the depth of the scene: ambient occlusion
//! (`shaders/ao.wgsl`, multiplied), atmosphere halos
//! (`shaders/atmosphere.wgsl`, blended, their rays stop at nearer geometry) and then the lens
//! flares of the stars (light quads in screen space, `shaders/star.wgsl`, added).

use wgpu::{
    BindGroup, BindGroupLayout, BlendComponent, BlendFactor, BlendOperation, BlendState,
    ColorTargetState, ColorWrites, CommandEncoder, Device, FragmentState, LoadOp, MultisampleState,
    Operations, PrimitiveState, RenderPassColorAttachment, RenderPassDescriptor, RenderPipeline,
    RenderPipelineDescriptor, ShaderStages, StoreOp, TextureView, VertexState,
};

use crate::gpu_mesh::GpuMesh;
use crate::mesh::DrawObject;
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

/// The atmosphere pipeline: premultiplied blending over the image, no depth attachment (the
/// shader reads the scene depth to cut its rays short at nearer objects).
pub(crate) fn atmosphere_pipeline(
    device: &Device,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
) -> RenderPipeline {
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("atmosphere"),
        layout: Some(layout),
        vertex: VertexState {
            module,
            entry_point: Some("vs_sphere"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: PrimitiveState::default(),
        depth_stencil: None,
        multisample: MultisampleState::default(),
        fragment: Some(FragmentState {
            module,
            entry_point: Some("fs_atmosphere"),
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
    /// The shadow maps, which the light shafts of the fog and the volumes of haze read.
    pub shadow_maps: &'a BindGroup,
    /// The records of the volumes of haze, and the distance between two of them.
    pub volumes: (&'a BindGroup, u32),
    /// The scissor rectangle of each volume's draw, and the target's size in pixels (to lift the
    /// scissor afterwards).
    pub volume_rects: (&'a [[u32; 4]], [u32; 2]),
}

/// The full-screen effects of the second pass.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Overlays {
    /// Ambient occlusion, multiplied over the scene before anything else.
    pub ao: bool,
    /// Fog, blended after the halos.
    pub fog: bool,
    /// Volumes of haze (their records are uploaded), blended after the fog, far to near.
    pub volumes: u32,
}

/// Multiplies the ambient occlusion (when on), blends the halos of the planets at the
/// object-block offsets `atmospheres`, then the fog (when on), then the volumes of haze, then adds the flares of `stars`,
/// onto `color`. Does nothing when there is nothing to draw.
pub(crate) fn encode(
    encoder: &mut CommandEncoder,
    color: &TextureView,
    pipelines: &Pipelines,
    binds: &FlareBinds,
    atmospheres: &[u32],
    stars: &[FlareDraw],
    overlays: Overlays,
) {
    if stars.is_empty()
        && atmospheres.is_empty()
        && !overlays.fog
        && !overlays.ao
        && overlays.volumes == 0
    {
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
    pass.set_bind_group(0, binds.globals, &[]);
    pass.set_bind_group(2, binds.materials, &[]);
    pass.set_bind_group(3, binds.depth, &[]);
    if overlays.ao {
        pass.set_pipeline(&pipelines.ao);
        pass.draw(0..3, 0..1);
    }
    pass.set_pipeline(&pipelines.atmosphere);
    for &offset in atmospheres {
        pass.set_bind_group(1, binds.objects, &[offset]);
        pass.draw(0..3, 0..1);
    }
    if overlays.fog {
        pass.set_pipeline(&pipelines.fog);
        pass.set_bind_group(1, binds.shadow_maps, &[]);
        pass.draw(0..3, 0..1);
    }
    if overlays.volumes > 0 {
        let (bind, stride) = binds.volumes;
        let (rects, size) = binds.volume_rects;
        pass.set_pipeline(&pipelines.volumes);
        // The volumes read the shadow maps where the other pipelines have their materials.
        pass.set_bind_group(2, binds.shadow_maps, &[]);
        for (i, &[x, y, w, h]) in rects.iter().enumerate().take(overlays.volumes as usize) {
            pass.set_scissor_rect(x, y, w, h);
            pass.set_bind_group(1, bind, &[i as u32 * stride]);
            pass.draw(0..3, 0..1);
        }
        pass.set_scissor_rect(0, 0, size[0], size[1]);
        pass.set_bind_group(2, binds.materials, &[]);
    }
    pass.set_pipeline(&pipelines.flare);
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

/// What the second pass draws for `drawable` (objects in draw order, `stride` bytes apart in the
/// object slots): the offsets of the planets that have an atmosphere, and the stars.
pub(crate) fn draws(
    drawable: &[(&DrawObject, &GpuMesh)],
    stride: usize,
) -> (Vec<u32>, Vec<FlareDraw>) {
    let offset = |i: usize| u32::try_from(i * stride).expect("object offset fits u32");
    let atmospheres = drawable
        .iter()
        .enumerate()
        .filter(|(_, (object, _))| object.planet.is_some_and(|p| p.atmosphere > 0.0))
        .map(|(i, _)| offset(i))
        .collect();
    let stars = drawable
        .iter()
        .enumerate()
        .filter_map(|(i, (object, _))| {
            let star = object.star.as_ref().filter(|_| object.planet.is_none())?;
            Some(FlareDraw {
                offset: offset(i),
                flare: star.flare,
                ghosts: star.ghosts,
            })
        })
        .collect();
    (atmospheres, stars)
}
