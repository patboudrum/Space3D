//! The GPU side of the shadows: the shadow-map array, its depth-only pipelines and the passes
//! that fill it (one per cascade). The maths is in `shadow.rs`, the lookup in `mesh_lit.wgsl`.

use std::collections::HashMap;

use glam::{DMat4, DVec3};
use space3d_spacekit::{MAX_CASCADES, ShadowParams};
use wgpu::{
    BindGroup, BindGroupLayout, Buffer, BufferUsages, CommandEncoder, CompareFunction,
    DepthBiasState, DepthStencilState, Device, Extent3d, FilterMode, LoadOp, Operations,
    PrimitiveState, Queue, RenderPassDepthStencilAttachment, RenderPassDescriptor, RenderPipeline,
    RenderPipelineDescriptor, ShaderStages, StencilState, StoreOp, Texture, TextureAspect,
    TextureDescriptor, TextureDimension, TextureUsages, TextureView, TextureViewDescriptor,
    TextureViewDimension, VertexState,
};

use crate::camera::Camera;
use crate::cull::View;
use crate::gpu_mesh::GpuMesh;
use crate::instance_shadow::{self, ShadowDraw, ShadowInstances};
use crate::instances::{INSTANCE_LAYOUT, InstanceBatch, InstanceBuffer};
use crate::lamp_shadow::{LampMaps, LampShadow};
use crate::mesh::{DrawObject, MeshKey, VERTEX_LAYOUT};
use crate::pipelines::Pipelines;
use crate::shadow::{self, CascadeSet, Sphere};
use crate::slots::ObjectSlots;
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
    /// The maps of the scene lamps.
    pub lamp: LampMaps,
    /// Group 3 of the lit pipelines.
    pub bind: BindGroup,
}

impl ShadowMaps {
    /// Resizes to `size` x `size` texels for the cascades and `lamp_size` for the lamps (a no-op
    /// if they already are).
    pub fn resize(
        &mut self,
        device: &Device,
        pipelines: &Pipelines,
        (size, lamp_size): (u32, u32),
    ) {
        if self.size != size || self.lamp.size != lamp_size {
            *self = Self::new(
                device,
                &pipelines.shadow_map_layout,
                &pipelines.shadow_matrix_layout,
                (size, lamp_size),
            );
        }
    }

    /// Maps of `size` x `size` texels, `MAX_CASCADES` layers, and the lamps' of `lamp_size`.
    pub fn new(
        device: &Device,
        map: &BindGroupLayout,
        matrix: &BindGroupLayout,
        (size, lamp_size): (u32, u32),
    ) -> Self {
        let lamp = LampMaps::new(device, matrix, lamp_size);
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
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&lamp.array),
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
            lamp,
            bind,
        }
    }
}

/// What the passes draw: the frame's objects with their uniform slots, and the plan saying what
/// each cascade received (`plan.objects` indexes `objects`).
pub(crate) struct Draws<'a> {
    pub objects: &'a [(&'a DrawObject, &'a GpuMesh)],
    pub plan: &'a Plan<'a>,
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

/// The shadow work of a frame: the cascades, and what each one receives.
pub(crate) struct Plan<'a> {
    pub set: CascadeSet,
    pub instances: ShadowInstances<'a>,
    /// For each cascade, the indices of the plain objects that can reach its map.
    pub objects: Vec<Vec<usize>>,
    /// The lamps that get maps, and for each map (`LampShadow::reaches`: a cube counts once, a sun
    /// once per cascade) the plain objects that can reach it. Their instanced draws follow the
    /// cascades' in `instances.cascades`.
    pub lamps: Vec<LampShadow>,
    pub lamp_objects: Vec<Vec<usize>>,
}

/// Fits the cascades to the camera and to what casts (the plain objects and every instance, in
/// view or not), then sorts both into the cascades and the lamps' maps they reach. `base` is the
/// number of instances the main pass already put in the buffer.
pub(crate) fn plan<'a>(
    (camera, aspect): (&Camera, f64),
    (params, to_light): (&ShadowParams, DVec3),
    objects: &[(&DrawObject, &GpuMesh)],
    (batches, meshes, view): (&[InstanceBatch], &'a HashMap<MeshKey, GpuMesh>, &View),
    mut lamps: Vec<LampShadow>,
    base: u32,
) -> Plan<'a> {
    let eye = camera.eye();
    let found = instance_shadow::casters(batches, meshes, view, eye);
    let plain = casters(objects, eye);
    let mut spheres: Vec<Sphere> = plain.iter().flatten().copied().collect();
    spheres.extend(found.iter().map(|c| c.sphere));
    let set = shadow::fit(camera, aspect, params, to_light, &spheres);
    // The suns' cascades are fitted like the key light's, at the resolution of the lamps' maps.
    let lamp_params = ShadowParams {
        resolution: crate::lamp_shadow::side(params, &lamps),
        ..*params
    };
    for lamp in &mut lamps {
        lamp.fit((camera, aspect), &lamp_params, &spheres);
    }
    let mut reaches = set.cascades.clone();
    reaches.extend(lamps.iter().flat_map(LampShadow::reaches));
    let instances = instance_shadow::prepare(batches, meshes, view, (&found, &reaches), base);
    let sort = |cascade: &crate::shadow::Cascade| -> Vec<usize> {
        let reached =
            |sphere: &Option<Sphere>| sphere.is_some_and(|(c, r)| cascade.bounds.reaches(c, r));
        (0..plain.len()).filter(|&k| reached(&plain[k])).collect()
    };
    let objects = set.cascades.iter().map(sort).collect();
    let lamp_objects = reaches[set.cascades.len()..].iter().map(sort).collect();
    Plan {
        set,
        instances,
        objects,
        lamps,
        lamp_objects,
    }
}

/// Bounding sphere of each plain object relative to `eye`, `None` for the ones that do not cast
/// (planets and stars), in the order of `objects`.
fn casters(objects: &[(&DrawObject, &GpuMesh)], eye: DVec3) -> Vec<Option<Sphere>> {
    objects
        .iter()
        .map(|(object, mesh)| {
            Draws::casts(object).then(|| {
                let (centre, radius) = mesh.sphere();
                (
                    object.world.transform_point3(centre.as_dvec3()) - eye,
                    f64::from(radius) * scale_of(&object.world),
                )
            })
        })
        .collect()
}

/// Largest stretch of a transform along an axis.
fn scale_of(world: &DMat4) -> f64 {
    [world.x_axis, world.y_axis, world.z_axis]
        .iter()
        .map(|a| a.truncate().length())
        .fold(0.0, f64::max)
}

/// Renders every cascade of the plan into `maps`.
pub(crate) fn encode(
    encoder: &mut CommandEncoder,
    queue: &Queue,
    pipelines: (&RenderPipeline, &RenderPipeline),
    maps: &ShadowMaps,
    draws: &Draws,
) {
    for (i, cascade) in draws.plan.set.cascades.iter().enumerate() {
        queue.write_buffer(
            &maps.matrices[i],
            0,
            &crate::mesh::f32_bytes(&cascade.view_proj.to_cols_array()),
        );
        draw_map(
            encoder,
            pipelines,
            (&maps.matrix_binds[i], &maps.layers[i]),
            (&draws.plan.objects[i], &draws.plan.instances.cascades[i]),
            draws,
        );
    }
}

/// One depth-only pass into the map `view`, seen through the matrix of `matrix`: the plain
/// objects `(indices into draws.objects)` then the instanced draws.
pub(crate) fn draw_map(
    encoder: &mut CommandEncoder,
    (plain, instanced): (&RenderPipeline, &RenderPipeline),
    (matrix, view): (&BindGroup, &TextureView),
    (objects, instance_draws): (&[usize], &[ShadowDraw]),
    draws: &Draws,
) {
    let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("shadow_pass"),
        color_attachments: &[],
        depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
            view,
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
    pass.set_bind_group(0, matrix, &[]);
    pass.set_pipeline(plain);
    for &k in objects {
        let mesh = draws.objects[k].1;
        let offset = u32::try_from(k * draws.stride).expect("object offset fits u32");
        pass.set_bind_group(1, &draws.slots.bind_group, &[offset]);
        pass.set_vertex_buffer(0, mesh.vertices.slice(..));
        pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..mesh.index_count, 0, 0..1);
    }
    pass.set_pipeline(instanced);
    // The instanced shader reads no object slot, but the layout wants one bound.
    pass.set_bind_group(1, &draws.slots.bind_group, &[0]);
    for draw in instance_draws {
        let mesh = draw.mesh;
        pass.set_vertex_buffer(0, mesh.vertices.slice(..));
        pass.set_vertex_buffer(1, draws.instances.slice(draw.first, draw.count));
        pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..mesh.index_count, 0, 0..draw.count);
    }
}
