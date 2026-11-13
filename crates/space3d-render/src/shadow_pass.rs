//! The GPU side of the shadows: the shadow-map array, its depth-only pipelines and the passes
//! that fill it (one per cascade). The maths is in `shadow.rs`, the lookup in `mesh_lit.wgsl`.

use glam::{DMat4, DVec3};
use space3d_spacekit::MAX_CASCADES;
use wgpu::{
    BindGroup, BindGroupLayout, Buffer, BufferUsages, CommandEncoder, CompareFunction,
    DepthBiasState, DepthStencilState, Device, Extent3d, FilterMode, LoadOp, Operations,
    PrimitiveState, Queue, RenderPassDepthStencilAttachment, RenderPassDescriptor, RenderPipeline,
    RenderPipelineDescriptor, ShaderStages, StencilState, StoreOp, Texture, TextureAspect,
    TextureDescriptor, TextureDimension, TextureUsages, TextureView, TextureViewDescriptor,
    TextureViewDimension, VertexState,
};

use crate::gpu_mesh::GpuMesh;
use crate::instances::{INSTANCE_LAYOUT, INSTANCE_STRIDE, InstanceBuffer, Prepared};
use crate::mesh::{DrawObject, VERTEX_LAYOUT};
use crate::shadow::{CascadeSet, Sphere};
use crate::slots::ObjectSlots;
use crate::viewport::DEPTH_FORMAT;

/// Layout of the group the lit pipelines read the maps from (group 3): the array and the
/// comparison sampler.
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
        source: wgpu::ShaderSource::Wgsl(include_str!("../../../shaders/shadow.wgsl").into()),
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

/// The shadow-map array (one layer per cascade) and what draws into / reads from it.
pub(crate) struct ShadowMaps {
    /// Side of a map in texels (1 while shadows are off: the lit pipelines still need a binding).
    pub size: u32,
    _texture: Texture,
    layers: Vec<TextureView>,
    matrices: Vec<Buffer>,
    matrix_binds: Vec<BindGroup>,
    /// Group 3 of the lit pipelines.
    pub bind: BindGroup,
}

impl ShadowMaps {
    /// Maps of `size` x `size` texels, `MAX_CASCADES` layers.
    pub fn new(
        device: &Device,
        map: &BindGroupLayout,
        matrix: &BindGroupLayout,
        size: u32,
    ) -> Self {
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("shadow_maps"),
            size: Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: MAX_CASCADES as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let layers: Vec<TextureView> = (0..MAX_CASCADES as u32)
            .map(|i| {
                texture.create_view(&TextureViewDescriptor {
                    dimension: Some(TextureViewDimension::D2),
                    base_array_layer: i,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let array = texture.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            aspect: TextureAspect::DepthOnly,
            ..Default::default()
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow_sampler"),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            compare: Some(CompareFunction::GreaterEqual),
            ..Default::default()
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow_map_bind"),
            layout: map,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&array),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let matrices: Vec<Buffer> = (0..MAX_CASCADES)
            .map(|_| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("shadow_matrix"),
                    size: 64,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            })
            .collect();
        let matrix_binds = matrices
            .iter()
            .map(|buffer| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("shadow_matrix_bind"),
                    layout: matrix,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    }],
                })
            })
            .collect();
        Self {
            size,
            _texture: texture,
            layers,
            matrices,
            matrix_binds,
            bind,
        }
    }
}

/// What the passes draw: the frame's objects and instanced draws with their uniform slots.
pub(crate) struct Draws<'a> {
    pub objects: &'a [(&'a DrawObject, &'a GpuMesh)],
    pub instanced: &'a [&'a GpuMesh],
    pub prepared: &'a Prepared,
    pub slots: &'a ObjectSlots,
    pub stride: usize,
    pub instances: &'a InstanceBuffer,
}

impl Draws<'_> {
    /// Whether an object takes part: planets and stars are analytic impostors, not meshes.
    fn casts(object: &DrawObject) -> bool {
        object.planet.is_none() && object.star.is_none()
    }
}

/// Bounding spheres of everything that casts, relative to `eye`: the plain objects, then every
/// instance of the instanced draws (`meshes[k]` is the mesh of `prepared.draws[k]`).
pub(crate) fn casters(
    objects: &[(&DrawObject, &GpuMesh)],
    (prepared, meshes): (&Prepared, &[&GpuMesh]),
    eye: DVec3,
) -> Vec<Sphere> {
    let mut out = Vec::new();
    for (object, mesh) in objects.iter().filter(|(o, _)| Draws::casts(o)) {
        let (centre, radius) = mesh.sphere();
        out.push((
            object.world.transform_point3(centre.as_dvec3()) - eye,
            f64::from(radius) * scale_of(&object.world),
        ));
    }
    let stride = INSTANCE_STRIDE as usize;
    for (draw, mesh) in prepared.draws.iter().zip(meshes) {
        let (centre, radius) = mesh.sphere();
        let c = centre.as_dvec3();
        let start = draw.first as usize * stride;
        for chunk in
            prepared.bytes[start..start + draw.count as usize * stride].chunks_exact(stride)
        {
            let m: Vec<f64> = chunk
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f64::from(f32::from_le_bytes(*b)))
                .collect();
            let at =
                |r: usize| m[r * 4] * c.x + m[r * 4 + 1] * c.y + m[r * 4 + 2] * c.z + m[r * 4 + 3];
            let column = |j: usize| DVec3::new(m[j], m[4 + j], m[8 + j]).length();
            let scale = column(0).max(column(1)).max(column(2));
            out.push((DVec3::new(at(0), at(1), at(2)), f64::from(radius) * scale));
        }
    }
    out
}

/// Largest stretch of a transform along an axis.
fn scale_of(world: &DMat4) -> f64 {
    [world.x_axis, world.y_axis, world.z_axis]
        .iter()
        .map(|a| a.truncate().length())
        .fold(0.0, f64::max)
}

/// Renders every cascade of `set` into `maps`.
pub(crate) fn encode(
    encoder: &mut CommandEncoder,
    queue: &Queue,
    (plain, instanced): (&RenderPipeline, &RenderPipeline),
    maps: &ShadowMaps,
    set: &CascadeSet,
    draws: &Draws,
) {
    for (i, cascade) in set.cascades.iter().enumerate() {
        queue.write_buffer(
            &maps.matrices[i],
            0,
            &crate::mesh::f32_bytes(&cascade.view_proj.to_cols_array()),
        );
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("shadow_pass"),
            color_attachments: &[],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &maps.layers[i],
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(0.0),
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &maps.matrix_binds[i], &[]);
        pass.set_pipeline(plain);
        for (k, (object, mesh)) in draws.objects.iter().enumerate() {
            if !Draws::casts(object) {
                continue;
            }
            let offset = u32::try_from(k * draws.stride).expect("object offset fits u32");
            pass.set_bind_group(1, &draws.slots.bind_group, &[offset]);
            pass.set_vertex_buffer(0, mesh.vertices.slice(..));
            pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..mesh.index_count, 0, 0..1);
        }
        pass.set_pipeline(instanced);
        for (k, (draw, mesh)) in draws.prepared.draws.iter().zip(draws.instanced).enumerate() {
            let offset = u32::try_from((draws.objects.len() + k) * draws.stride)
                .expect("object offset fits u32");
            pass.set_bind_group(1, &draws.slots.bind_group, &[offset]);
            pass.set_vertex_buffer(0, mesh.vertices.slice(..));
            pass.set_vertex_buffer(1, draws.instances.slice(draw.first, draw.count));
            pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..mesh.index_count, 0, 0..draw.count);
        }
    }
}
