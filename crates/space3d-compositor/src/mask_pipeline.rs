//! The pipelines of the blend and of the identifier mask (see `shaders/mask.wgsl`). Their layout
//! is the usual one plus a third image (binding 4) that the blend reads as its mask.

use wgpu::{BindGroupLayout, BindGroupLayoutEntry, ComputePipeline, Device};

use crate::gpu::texture_entry;

/// The blend and the identifier mask.
pub(crate) struct MaskPipelines {
    /// The usual bindings plus a 2D image at binding 4 (the blend's).
    pub(crate) layout: BindGroupLayout,
    pub(crate) blend: ComputePipeline,
    pub(crate) id_mask: ComputePipeline,
}

impl MaskPipelines {
    /// Builds both pipelines; `entries` are the usual four bindings.
    pub(crate) fn new(
        device: &Device,
        usual: &BindGroupLayout,
        entries: &[BindGroupLayoutEntry; 4],
    ) -> Self {
        let mut all = entries.to_vec();
        all.push(texture_entry(4));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("composite_mask_layout"),
            entries: &all,
        });
        let layouts = [&layout, usual].map(|layout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("composite_mask_pipeline_layout"),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            })
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("mask"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../../../shaders/mask.wgsl").into()),
        });
        let make = |entry: &'static str, layout: &wgpu::PipelineLayout| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(layout),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            // The identifier mask reads no third image: it takes the usual layout.
            blend: make("blend", &layouts[0]),
            id_mask: make("id_mask", &layouts[1]),
            layout,
        }
    }
}
