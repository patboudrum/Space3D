//! Render pipelines of the viewport: sky, grid, lit meshes, planets, stars, selection outline,
//! shadow maps.

use wgpu::{
    BindGroupLayout, BlendState, BufferBindingType, ColorTargetState, ColorWrites, CompareFunction,
    DepthBiasState, DepthStencilState, Device, Face, FragmentState, FrontFace, MultisampleState,
    PrimitiveState, RenderPipeline, RenderPipelineDescriptor, ShaderModuleDescriptor, ShaderSource,
    ShaderStages, StencilState, VertexState,
};

use crate::instances::INSTANCE_LAYOUT;
use crate::mesh::{OBJECT_SIZE, VERTEX_LAYOUT};
use crate::viewport::{COLOR_FORMAT, DEPTH_FORMAT};

/// All pipelines plus the bind group layouts they share.
pub(crate) struct Pipelines {
    pub globals_layout: BindGroupLayout,
    pub object_layout: BindGroupLayout,
    pub material_layout: BindGroupLayout,
    pub sky: RenderPipeline,
    pub grid: RenderPipeline,
    /// The grid again, writing its depth: the TAA reprojects it with the rest of the picture.
    pub grid_taa: RenderPipeline,
    pub mesh: RenderPipeline,
    pub outline: RenderPipeline,
    /// Like `mesh`, with a per-instance model matrix.
    pub instanced: RenderPipeline,
    /// Procedural planets on a sphere mesh.
    pub planet: RenderPipeline,
    /// Atmosphere halo, drawn on a shell sphere over the planet.
    pub atmosphere: RenderPipeline,
    /// Planet rings, a blended quad in the equatorial plane.
    pub ring: RenderPipeline,
    /// Glowing star body, on the planet sphere.
    pub star: RenderPipeline,
    /// Lens flare quads of the stars (second pass, reads the scene depth).
    pub flare: RenderPipeline,
    /// Layout of the scene depth bound for the flare pass (group 3).
    pub depth_layout: BindGroupLayout,
    /// Depth-of-field blur of the finished scene.
    pub dof: RenderPipeline,
    /// Layout of the scene colour and depth bound for it (group 1).
    pub dof_layout: BindGroupLayout,
    /// Fog blended over the finished scene (second pass, reads the scene depth).
    pub fog: RenderPipeline,
    /// Local volumes of haze blended over the finished scene after the fog, and the layout of
    /// their record (group 1).
    pub volumes: RenderPipeline,
    pub volumes_layout: BindGroupLayout,
    /// Ambient occlusion multiplied over the finished scene (second pass, reads the scene depth).
    pub ao: RenderPipeline,
    /// Temporal anti-aliasing of the finished scene, and the layout of what it reads (group 1).
    pub taa: RenderPipeline,
    pub taa_layout: BindGroupLayout,
    /// Bloom of the finished image, and the layout of the texture each of its passes reads.
    pub bloom: crate::bloom::BloomPipelines,
    pub bloom_layout: BindGroupLayout,
    /// Depth-only passes of the shadow maps: plain and instanced meshes.
    pub shadow: RenderPipeline,
    pub shadow_instanced: RenderPipeline,
    /// Layout of a cascade's matrix (group 0 of the shadow passes).
    pub shadow_matrix_layout: BindGroupLayout,
    /// Layout of the shadow maps as the lit pipelines read them (group 3).
    pub shadow_map_layout: BindGroupLayout,
    /// Pipelines of the data passes (normal, ID, emission, depth).
    pub aov: crate::aov::AovPipelines,
}

fn uniform_layout(device: &Device, label: &str, dynamic: bool) -> BindGroupLayout {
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

struct Spec<'a> {
    label: &'a str,
    module: &'a wgpu::ShaderModule,
    entries: (&'a str, &'a str),
    layout: &'a wgpu::PipelineLayout,
    vertex_buffers: &'a [Option<wgpu::VertexBufferLayout<'static>>],
    depth_write: bool,
    depth_compare: CompareFunction,
    blend: Option<BlendState>,
    cull: Option<Face>,
}

fn build(device: &Device, spec: Spec) -> RenderPipeline {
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

impl Pipelines {
    pub fn new(device: &Device) -> Self {
        let common = include_str!("../../../shaders/viewport_common.wgsl");
        let noise = include_str!("../../../shaders/noise.wgsl");
        let module = |label, parts: &[&str]| {
            device.create_shader_module(ShaderModuleDescriptor {
                label: Some(label),
                source: ShaderSource::Wgsl(format!("{common}\n{}", parts.join("\n")).into()),
            })
        };
        let sky_module = module("sky", &[noise, include_str!("../../../shaders/sky.wgsl")]);
        let grid_module = module("grid", &[include_str!("../../../shaders/grid.wgsl")]);
        let mesh_module = module(
            "mesh_lit",
            &[
                noise,
                include_str!("../../../shaders/mesh_lit.wgsl"),
                include_str!("../../../shaders/lamp_surface.wgsl"),
                include_str!("../../../shaders/hull.wgsl"),
                include_str!("../../../shaders/emission.wgsl"),
                include_str!("../../../shaders/sphere.wgsl"),
                include_str!("../../../shaders/planet_surface.wgsl"),
                include_str!("../../../shaders/planet.wgsl"),
                include_str!("../../../shaders/atmosphere.wgsl"),
                include_str!("../../../shaders/ring_surface.wgsl"),
                include_str!("../../../shaders/ring.wgsl"),
                include_str!("../../../shaders/eclipse.wgsl"),
                include_str!("../../../shaders/star.wgsl"),
                include_str!("../../../shaders/aov.wgsl"),
            ],
        );

        let globals_layout = uniform_layout(device, "viewport_globals_layout", false);
        let object_layout = uniform_layout(device, "viewport_object_layout", true);
        let material_layout = crate::material::layout(device);
        let layout = |label, groups: &[Option<&BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let grid_layout = layout("grid_layout", &[Some(&globals_layout)]);
        let shadow_map_layout = crate::shadow_pass::map_layout(device);
        let shadow_matrix_layout = crate::shadow_pass::matrix_layout(device);
        let mesh_layout = layout(
            "mesh_layout",
            &[
                Some(&globals_layout),
                Some(&object_layout),
                Some(&material_layout),
                Some(&shadow_map_layout),
            ],
        );
        let shadow_layout = layout(
            "shadow_layout",
            &[Some(&shadow_matrix_layout), Some(&object_layout)],
        );
        let (shadow, shadow_instanced) = crate::shadow_pass::pipelines(device, &shadow_layout);

        // The sky covers the whole target and sits behind everything: no depth test or write.
        let sky = build(
            device,
            Spec {
                label: "sky",
                module: &sky_module,
                entries: ("vs_main", "fs_main"),
                layout: &grid_layout,
                vertex_buffers: &[],
                depth_write: false,
                depth_compare: CompareFunction::Always,
                blend: None,
                cull: None,
            },
        );
        let grid = build(
            device,
            Spec {
                label: "grid",
                module: &grid_module,
                entries: ("vs_main", "fs_main"),
                layout: &grid_layout,
                vertex_buffers: &[],
                depth_write: false,
                depth_compare: CompareFunction::Greater,
                blend: Some(BlendState::ALPHA_BLENDING),
                cull: None,
            },
        );
        let grid_taa = build(
            device,
            Spec {
                label: "grid_taa",
                module: &grid_module,
                entries: ("vs_main", "fs_main"),
                layout: &grid_layout,
                vertex_buffers: &[],
                depth_write: true,
                depth_compare: CompareFunction::Greater,
                blend: Some(BlendState::ALPHA_BLENDING),
                cull: None,
            },
        );
        // No culling: planes are visible from both sides (the shader lights the facing side).
        let mesh = build(
            device,
            Spec {
                label: "mesh_lit",
                module: &mesh_module,
                entries: ("vs_main", "fs_main"),
                layout: &mesh_layout,
                vertex_buffers: &[Some(VERTEX_LAYOUT)],
                depth_write: true,
                depth_compare: CompareFunction::Greater,
                blend: None,
                cull: None,
            },
        );
        let outline = build(
            device,
            Spec {
                label: "mesh_outline",
                module: &mesh_module,
                entries: ("vs_outline", "fs_outline"),
                layout: &mesh_layout,
                vertex_buffers: &[Some(VERTEX_LAYOUT)],
                depth_write: true,
                depth_compare: CompareFunction::Greater,
                blend: None,
                cull: None,
            },
        );
        let instanced = build(
            device,
            Spec {
                label: "mesh_instanced",
                module: &mesh_module,
                entries: ("vs_instanced", "fs_main"),
                layout: &mesh_layout,
                vertex_buffers: &[Some(VERTEX_LAYOUT), Some(INSTANCE_LAYOUT)],
                depth_write: true,
                depth_compare: CompareFunction::Greater,
                blend: None,
                cull: None,
            },
        );
        let planet = build(
            device,
            Spec {
                label: "planet",
                module: &mesh_module,
                entries: ("vs_sphere", "fs_planet"),
                layout: &mesh_layout,
                vertex_buffers: &[],
                depth_write: true,
                depth_compare: CompareFunction::Greater,
                blend: None,
                cull: None,
            },
        );
        // The ring is blended and tested against the depth of the planets, but writes none: the
        // quad is a flat disc seen from both sides.
        let ring = build(
            device,
            Spec {
                label: "ring",
                module: &mesh_module,
                entries: ("vs_ring", "fs_ring"),
                layout: &mesh_layout,
                vertex_buffers: &[],
                depth_write: false,
                depth_compare: CompareFunction::Greater,
                blend: Some(BlendState::ALPHA_BLENDING),
                cull: None,
            },
        );
        let aov = crate::aov::AovPipelines::new(device, &mesh_module, &mesh_layout);
        let star = build(
            device,
            Spec {
                label: "star",
                module: &mesh_module,
                entries: ("vs_sphere", "fs_star"),
                layout: &mesh_layout,
                vertex_buffers: &[],
                depth_write: true,
                depth_compare: CompareFunction::Greater,
                blend: None,
                cull: None,
            },
        );
        let depth_layout = crate::flare::depth_layout(device);
        let flare_layout = layout(
            "flare_layout",
            &[
                Some(&globals_layout),
                Some(&object_layout),
                Some(&material_layout),
                Some(&depth_layout),
            ],
        );
        let flare = crate::flare::pipeline(device, &mesh_module, &flare_layout);
        // The halos belong to the second pass too (see `flare.rs`): they read the scene depth.
        let atmosphere = crate::flare::atmosphere_pipeline(device, &mesh_module, &flare_layout);
        let dof_layout = crate::dof::layout(device);
        let dof_module = module("dof", &[include_str!("../../../shaders/dof.wgsl")]);
        let dof_pipeline_layout = layout("dof_layout", &[Some(&globals_layout), Some(&dof_layout)]);
        let dof = crate::dof::pipeline(device, &dof_module, &dof_pipeline_layout);
        let fog_module = module("fog", &[noise, include_str!("../../../shaders/fog.wgsl")]);
        let fog_layout = layout(
            "fog_layout",
            &[
                Some(&globals_layout),
                Some(&shadow_map_layout),
                None,
                Some(&depth_layout),
            ],
        );
        let fog = crate::fog::pipeline(device, &fog_module, &fog_layout);
        let volumes_module = module(
            "volumes",
            &[noise, include_str!("../../../shaders/volumes.wgsl")],
        );
        let volumes_layout = crate::volumes::layout(device);
        let volumes_pipeline_layout = layout(
            "volumes_pipeline_layout",
            &[
                Some(&globals_layout),
                Some(&volumes_layout),
                Some(&shadow_map_layout),
                Some(&depth_layout),
            ],
        );
        let volumes = crate::volumes::pipeline(device, &volumes_module, &volumes_pipeline_layout);
        let ao_module = module("ao", &[include_str!("../../../shaders/ao.wgsl")]);
        let ao_layout = layout(
            "ao_layout",
            &[Some(&globals_layout), None, None, Some(&depth_layout)],
        );
        let ao = crate::ao::pipeline(device, &ao_module, &ao_layout);
        let taa_module = module("taa", &[include_str!("../../../shaders/taa.wgsl")]);
        let taa_layout = crate::taa::layout(device);
        let taa_pipeline_layout = layout(
            "taa_pipeline_layout",
            &[Some(&globals_layout), Some(&taa_layout)],
        );
        let taa = crate::taa::pipeline(device, &taa_module, &taa_pipeline_layout);
        let bloom_module = module("bloom", &[include_str!("../../../shaders/bloom.wgsl")]);
        let bloom_layout = crate::bloom::layout(device);
        let bloom_pipeline_layout = layout(
            "bloom_pipeline_layout",
            &[Some(&globals_layout), Some(&bloom_layout)],
        );
        let bloom =
            crate::bloom::BloomPipelines::new(device, &bloom_module, &bloom_pipeline_layout);
        Self {
            globals_layout,
            object_layout,
            material_layout,
            sky,
            grid,
            grid_taa,
            mesh,
            outline,
            instanced,
            planet,
            atmosphere,
            ring,
            star,
            flare,
            depth_layout,
            dof,
            dof_layout,
            fog,
            volumes,
            volumes_layout,
            ao,
            taa,
            taa_layout,
            bloom,
            bloom_layout,
            shadow,
            shadow_instanced,
            shadow_matrix_layout,
            shadow_map_layout,
            aov,
        }
    }
}
