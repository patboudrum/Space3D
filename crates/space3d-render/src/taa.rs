//! Temporal anti-aliasing: the scene is drawn with the projection shifted by a sub-pixel jitter
//! that changes every frame, and a full-screen pass (`shaders/taa.wgsl`) blends it with the
//! previous resolved image, reprojected from the depth. Two history textures alternate: one is
//! read while the other is written (together with the picture). Off, none of this exists and the
//! image is the one without it.

use glam::{DVec3, Mat4};
use wgpu::{
    BindGroup, BindGroupLayout, Buffer, BufferUsages, ColorTargetState, ColorWrites,
    CommandEncoder, Device, FragmentState, LoadOp, MultisampleState, Operations, PipelineLayout,
    PrimitiveState, RenderPassColorAttachment, RenderPassDescriptor, RenderPipeline,
    RenderPipelineDescriptor, ShaderStages, StoreOp, Texture, TextureFormat, TextureView,
    VertexState,
};

use crate::dof;
use crate::mesh::f32_bytes;
use crate::pipelines::Pipelines;
use crate::target::Target;
use crate::viewport::COLOR_FORMAT;

/// The history keeps more than 8 bits, so slow blends do not stall on rounding.
pub(crate) const HISTORY_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

/// Size in bytes of the uniform block of the pass: a matrix and a `vec4`.
const UNIFORM_SIZE: u64 = (16 + 4) * 4;

/// What the previous frame looked at: the view and where the eye was.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Previous {
    /// Camera-relative position to clip space, without the jitter.
    pub view_proj: Mat4,
    /// The eye, in world units.
    pub eye: DVec3,
}

/// Layout of the bind group of the pass (group 1): scene, history, depth, sampler, uniform.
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
    let float = wgpu::TextureSampleType::Float { filterable: true };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("taa_layout"),
        entries: &[
            texture(0, float),
            texture(1, float),
            texture(2, wgpu::TextureSampleType::Depth),
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(UNIFORM_SIZE),
                },
                count: None,
            },
        ],
    })
}

/// The resolve pipeline: two outputs (the picture, the history), no blending, no depth.
pub(crate) fn pipeline(
    device: &Device,
    module: &wgpu::ShaderModule,
    layout: &PipelineLayout,
) -> RenderPipeline {
    let target = |format| {
        Some(ColorTargetState {
            format,
            blend: None,
            write_mask: ColorWrites::ALL,
        })
    };
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("taa"),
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
            targets: &[target(COLOR_FORMAT), target(HISTORY_FORMAT)],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// The textures and bind groups of the resolve, for one render target size.
pub(crate) struct TaaTargets {
    history: [TextureView; 2],
    /// Bind group `k` reads history `k` (and writes the other one).
    binds: [BindGroup; 2],
    uniform: Buffer,
    /// Where the picture goes when depth of field comes next, and what the blur reads then.
    pub out_view: TextureView,
    pub dof_bind: BindGroup,
    // Kept alive by their views.
    _textures: (Texture, Texture, Texture),
}

impl TaaTargets {
    /// Allocates for `target`.
    pub fn new(device: &Device, pipelines: &Pipelines, target: &Target) -> Self {
        let make = |label, format| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: target.size[0],
                    height: target.size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let (a, b) = (
            make("taa_history_a", HISTORY_FORMAT),
            make("taa_history_b", HISTORY_FORMAT),
        );
        let out = make("taa_out", COLOR_FORMAT);
        let view = |t: &Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
        let history = [view(&a), view(&b)];
        let out_view = view(&out);
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("taa_uniform"),
            size: UNIFORM_SIZE,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("taa_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let bind = |past: &TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("taa_bind"),
                layout: &pipelines.taa_layout,
                entries: &[
                    entry(0, wgpu::BindingResource::TextureView(&target.scene_view)),
                    entry(1, wgpu::BindingResource::TextureView(past)),
                    entry(2, wgpu::BindingResource::TextureView(&target.depth_only)),
                    entry(3, wgpu::BindingResource::Sampler(&sampler)),
                    entry(4, uniform.as_entire_binding()),
                ],
            })
        };
        Self {
            binds: [bind(&history[0]), bind(&history[1])],
            dof_bind: dof::bind_group(device, &pipelines.dof_layout, &out_view, &target.depth_only),
            history,
            uniform,
            out_view,
            _textures: (a, b, out),
        }
    }

    /// Resolves the scene into `out` and the history that is not `read`. `previous` is `None`
    /// when there is no usable history (first frame, or after a resize): the image is then the
    /// scene as it is.
    #[allow(clippy::too_many_arguments)]
    pub fn encode(
        &self,
        (encoder, queue): (&mut CommandEncoder, &wgpu::Queue),
        pipeline: &RenderPipeline,
        globals: &BindGroup,
        read: usize,
        out: &TextureView,
        (camera_eye, previous, feedback): (DVec3, Option<&Previous>, f32),
    ) {
        let (matrix, delta, keep) = match previous {
            Some(p) => (p.view_proj, camera_eye - p.eye, feedback),
            None => (Mat4::IDENTITY, DVec3::ZERO, 0.0),
        };
        let mut floats = matrix.to_cols_array().to_vec();
        floats.extend([delta.x as f32, delta.y as f32, delta.z as f32, keep]);
        queue.write_buffer(&self.uniform, 0, &f32_bytes(&floats));
        let attachment = |view| {
            Some(RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(wgpu::Color::BLACK),
                    store: StoreOp::Store,
                },
            })
        };
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("taa_pass"),
            color_attachments: &[attachment(out), attachment(&self.history[1 - read])],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, globals, &[]);
        pass.set_bind_group(1, &self.binds[read], &[]);
        pass.draw(0..3, 0..1);
    }
}

fn entry<'a>(binding: u32, resource: wgpu::BindingResource<'a>) -> wgpu::BindGroupEntry<'a> {
    wgpu::BindGroupEntry { binding, resource }
}
