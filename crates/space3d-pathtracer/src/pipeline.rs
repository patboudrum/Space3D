//! The compute pipeline: shader sources put together, bind group layout.

use wgpu::{
    BindGroupLayoutEntry, BindingType, BufferBindingType, ComputePipeline, Device,
    SamplerBindingType, ShaderStages, TextureSampleType, TextureViewDimension,
};

/// Bytes of the uniform block: 75 `vec4` (see `Params` in `pathtrace.wgsl`): the camera, sky,
/// fog and the volumes' 57, then the tile, the limits and the occlusion pass's radius.
pub(crate) const PARAMS_SIZE: u64 = (18 + 57) * 16;

fn buffer(binding: u32, ty: BufferBindingType) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::COMPUTE,
        ty: BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

/// The compute pipelines, which share one bind group layout: the progressive tracer (`main`),
/// the data passes (`pass_main`) and the ambient occlusion pass (`ao_main`).
#[derive(Clone)]
pub(crate) struct Pipelines {
    pub tracer: ComputePipeline,
    pub passes: ComputePipeline,
    pub ao: ComputePipeline,
}

/// Compiles the tracer. Bindings: 0 parameters, 1 nodes, 2 triangles, 3 materials, 4 lights,
/// 5 accumulation (written), 6 sky sampling table, 7 emissive triangles, 8 multiple-scattering
/// table (uniform), 9 planets and stars (uniform), 10 instances, 11 identifier of each triangle, 12 base colour maps (texture array), 13 their sampler.
/// The lights are a uniform (binding 4): a device offers eight storage buffers per stage, and
/// these are eight. Past 64 lights the lamps live in the emissive buffer (binding 7, `lamps.rs`).
pub(crate) fn create(device: &Device) -> Pipelines {
    // Declaration order does not matter in WGSL: the files are simply joined.
    let source = [
        include_str!("../../../shaders/noise.wgsl"),
        include_str!("../../../shaders/hull.wgsl"),
        include_str!("../../../shaders/emission.wgsl"),
        include_str!("../../../shaders/planet_surface.wgsl"),
        include_str!("../../../shaders/ring_surface.wgsl"),
        include_str!("../../../shaders/pathtrace_bodies.wgsl"),
        include_str!("../../../shaders/pathtrace_atmo.wgsl"),
        include_str!("../../../shaders/pathtrace_instances.wgsl"),
        include_str!("../../../shaders/pathtrace_layers.wgsl"),
        include_str!("../../../shaders/pathtrace_ms.wgsl"),
        include_str!("../../../shaders/pathtrace_env.wgsl"),
        include_str!("../../../shaders/pathtrace_lamps.wgsl"),
        include_str!("../../../shaders/pathtrace_glow.wgsl"),
        include_str!("../../../shaders/pathtrace_fog.wgsl"),
        include_str!("../../../shaders/pathtrace_volumes.wgsl"),
        include_str!("../../../shaders/pathtrace.wgsl"),
        include_str!("../../../shaders/pathtrace_pass.wgsl"),
        include_str!("../../../shaders/pathtrace_ao.wgsl"),
    ]
    .join("\n");
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("pathtrace"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let read = BufferBindingType::Storage { read_only: true };
    let entries: Vec<_> = [
        BufferBindingType::Uniform,
        read,
        read,
        read,
        BufferBindingType::Uniform,
        BufferBindingType::Storage { read_only: false },
        read,
        read,
        BufferBindingType::Uniform,
        BufferBindingType::Uniform,
        read,
        read,
    ]
    .into_iter()
    .enumerate()
    .map(|(i, ty)| buffer(i as u32, ty))
    .chain([
        BindGroupLayoutEntry {
            binding: 12,
            visibility: ShaderStages::COMPUTE,
            ty: BindingType::Texture {
                sample_type: TextureSampleType::Float { filterable: true },
                view_dimension: TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        },
        BindGroupLayoutEntry {
            binding: 13,
            visibility: ShaderStages::COMPUTE,
            ty: BindingType::Sampler(SamplerBindingType::Filtering),
            count: None,
        },
    ])
    .collect();
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("pathtrace_layout"),
        entries: &entries,
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("pathtrace_pipeline_layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let make = |entry: &'static str| {
        device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(entry),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            cache: None,
        })
    };
    Pipelines {
        tracer: make("main"),
        passes: make("pass_main"),
        ao: make("ao_main"),
    }
}
