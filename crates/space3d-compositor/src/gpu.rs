//! GPU evaluation: one compute pass per node, on `rgba16float` textures.

use wgpu::{
    BindGroupLayoutEntry, BindingType, ComputePipeline, Device, Extent3d, Queue, ShaderStages,
    StorageTextureAccess, Texture, TextureFormat, TextureSampleType, TextureUsages,
    TextureViewDimension,
};

use crate::error::CompositeError;
use crate::graph::{Graph, NodeId};
use crate::half::f32_to_f16;
use crate::kind::NodeKind;
use crate::mask_pipeline::MaskPipelines;
use crate::readback::Evaluated;
use crate::run::Run;

const FORMAT: TextureFormat = TextureFormat::Rgba16Float;
pub(crate) const TILE: u32 = 8;

/// A linear RGBA image the graph's source nodes read.
#[derive(Debug, Clone, Copy)]
pub struct SourceImage<'a> {
    /// Name the source nodes ask for.
    pub name: &'a str,
    /// Width and height in pixels.
    pub size: [u32; 2],
    /// `4 * width * height` floats, row by row from the top.
    pub rgba: &'a [f32],
}

/// How many floats the uniform buffer of a pass holds (four `vec4`s).
pub(crate) const PARAMS: usize = 16;

/// Uniform values from the first few parameters of a pass, the rest zero.
pub(crate) fn params<const N: usize>(values: [f32; N]) -> [f32; PARAMS] {
    let mut all = [0.0; PARAMS];
    all[..N].copy_from_slice(&values);
    all
}

/// Evaluates [`Graph`]s on the GPU.
pub struct Compositor {
    pub(crate) device: Device,
    pub(crate) queue: Queue,
    pub(crate) layout: wgpu::BindGroupLayout,
    pub(crate) exposure: ComputePipeline,
    pub(crate) saturation: ComputePipeline,
    pub(crate) mask: MaskPipelines,
    pub(crate) glare: GlarePipelines,
    pub(crate) grade: GradePipelines,
    pub(crate) lens: LensPipelines,
    pub(crate) depth: DepthPipelines,
    /// The layout of the passes that also read a 3D table (binding 4).
    pub(crate) lut_layout: wgpu::BindGroupLayout,
    pub(crate) lut: ComputePipeline,
    pub(crate) gradient: ComputePipeline,
    pub(crate) paint: ComputePipeline,
}

/// The colour grading passes (see `shaders/grade.wgsl`).
pub(crate) struct GradePipelines {
    pub(crate) curves: ComputePipeline,
    pub(crate) split_tone: ComputePipeline,
}

/// The lens and film passes (see `shaders/lens.wgsl`).
pub(crate) struct LensPipelines {
    pub(crate) vignette: ComputePipeline,
    pub(crate) aberration: ComputePipeline,
    pub(crate) grain: ComputePipeline,
    pub(crate) blur: ComputePipeline,
    pub(crate) sharpen: ComputePipeline,
}

/// The depth-driven passes (see `shaders/depth.wgsl`).
pub(crate) struct DepthPipelines {
    pub(crate) fog: ComputePipeline,
    pub(crate) dof: ComputePipeline,
}

/// The passes of a glare (see `shaders/glare.wgsl`).
pub(crate) struct GlarePipelines {
    pub(crate) threshold: ComputePipeline,
    pub(crate) blur: ComputePipeline,
    pub(crate) add: ComputePipeline,
}

pub(crate) fn texture_entry(binding: u32) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::COMPUTE,
        ty: BindingType::Texture {
            sample_type: TextureSampleType::Float { filterable: false },
            view_dimension: TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

impl Compositor {
    /// A compositor on this device (the pipelines are built now).
    pub fn new(device: &Device, queue: &Queue) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("composite"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("../../../shaders/composite.wgsl").into(),
            ),
        });
        let layout_entries = [
            BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::COMPUTE,
                ty: BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            texture_entry(1),
            texture_entry(2),
            BindGroupLayoutEntry {
                binding: 3,
                visibility: ShaderStages::COMPUTE,
                ty: BindingType::StorageTexture {
                    access: StorageTextureAccess::WriteOnly,
                    format: FORMAT,
                    view_dimension: TextureViewDimension::D2,
                },
                count: None,
            },
        ];
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("composite_layout"),
            entries: &layout_entries,
        });
        let lut_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("composite_lut_layout"),
            entries: &[
                layout_entries[0],
                layout_entries[1],
                layout_entries[2],
                layout_entries[3],
                BindGroupLayoutEntry {
                    binding: 4,
                    visibility: ShaderStages::COMPUTE,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: false },
                        view_dimension: TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let lut_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("composite_lut_pipeline_layout"),
            bind_group_layouts: &[Some(&lut_layout)],
            immediate_size: 0,
        });
        let lut_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lut"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../../../shaders/lut.wgsl").into()),
        });
        let lut = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("lut"),
            layout: Some(&lut_pipeline_layout),
            module: &lut_module,
            entry_point: Some("apply_lut"),
            compilation_options: Default::default(),
            cache: None,
        });
        let mask = MaskPipelines::new(device, &layout, &layout_entries);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("composite_pipeline_layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let glare_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("glare"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../../../shaders/glare.wgsl").into()),
        });
        let grade_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("grade"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../../../shaders/grade.wgsl").into()),
        });
        let lens_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lens"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../../../shaders/lens.wgsl").into()),
        });
        let depth_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("depth"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../../../shaders/depth.wgsl").into()),
        });
        let make = |module: &wgpu::ShaderModule, entry: &'static str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            device: device.clone(),
            queue: queue.clone(),
            layout,
            lut_layout,
            lut,
            gradient: crate::run::gradient_pipeline(device, &pipeline_layout),
            paint: crate::run::paint_pipeline(device, &pipeline_layout),
            exposure: make(&module, "exposure"),
            saturation: make(&module, "saturation"),
            mask,
            glare: GlarePipelines {
                threshold: make(&glare_module, "threshold"),
                blur: make(&glare_module, "blur"),
                add: make(&glare_module, "glare_add"),
            },
            grade: GradePipelines {
                curves: make(&grade_module, "curves"),
                split_tone: make(&grade_module, "split_tone"),
            },
            lens: LensPipelines {
                vignette: make(&lens_module, "vignette"),
                aberration: make(&lens_module, "aberration"),
                grain: make(&lens_module, "grain"),
                blur: make(&lens_module, "blur"),
                sharpen: make(&lens_module, "sharpen"),
            },
            depth: DepthPipelines {
                fog: make(&depth_module, "fog"),
                dof: make(&depth_module, "dof"),
            },
        }
    }

    /// Evaluates the graph up to its first output node. An input nothing feeds reads black.
    /// Every image of the evaluation must have the same size.
    pub fn evaluate(
        &self,
        graph: &Graph,
        sources: &[SourceImage],
    ) -> Result<Evaluated, CompositeError> {
        let output = graph.output().ok_or(CompositeError::NoOutput)?;
        let order = graph.order_for(output);
        let size = self.common_size(graph, &order, sources)?;
        let mut run = Run::new(self, size);
        for node in graph.nodes().iter().filter(|n| order.contains(&n.id)) {
            for id in node.inputs.iter().flatten() {
                *run.uses.entry(*id).or_insert(0usize) += 1;
            }
        }
        for id in &order {
            let node = graph.node(*id).expect("ordered nodes exist");
            let [a, b] = [0, 1].map(|slot| node.inputs.get(slot).copied().flatten());
            let result = match &node.kind {
                NodeKind::Source { name } => {
                    let image = sources.iter().find(|s| s.name == name).expect("checked");
                    self.upload(size, image.rgba)
                }
                NodeKind::Exposure { stops } => run.pass(&self.exposure, params([*stops]), &[a]),
                NodeKind::Saturation { amount } => {
                    run.pass(&self.saturation, params([*amount]), &[a])
                }
                NodeKind::Mix { .. } | NodeKind::IdMask { .. } => {
                    let [_, _, c] = [0, 1, 2].map(|slot| node.inputs.get(slot).copied().flatten());
                    run.mask(&node.kind, [a, b, c])
                }
                NodeKind::Gradient { .. } => run.gradient(&node.kind),
                NodeKind::Paint { .. } => run.paint(&node.kind, a),
                NodeKind::Glare { .. } => run.glare(&node.kind, a),
                NodeKind::Curves { .. } => run.curves(&node.kind, a),
                NodeKind::SplitTone { .. } => run.split_tone(&node.kind, a),
                NodeKind::Lut { .. } => run.lut(&node.kind, a)?,
                NodeKind::Vignette { .. }
                | NodeKind::ChromaticAberration { .. }
                | NodeKind::Grain { .. }
                | NodeKind::Sharpen { .. } => run.lens(&node.kind, a),
                NodeKind::DepthOfField { .. } | NodeKind::DepthFog { .. } => {
                    run.depth(&node.kind, a, b)
                }
                NodeKind::Output => run.hand_over(a),
            };
            run.results.insert(*id, result);
        }
        let texture = run.results.remove(&output).expect("the output was run");
        self.queue.submit([run.encoder.finish()]);
        Ok(Evaluated {
            device: self.device.clone(),
            queue: self.queue.clone(),
            size,
            texture,
        })
    }

    /// The size every source in `order` shares, after checking the images.
    fn common_size(
        &self,
        graph: &Graph,
        order: &[NodeId],
        sources: &[SourceImage],
    ) -> Result<[u32; 2], CompositeError> {
        let limit = self.device.limits().max_texture_dimension_2d;
        let mut size: Option<[u32; 2]> = None;
        let mut generated = false;
        for id in order {
            let kind = graph.node(*id).map(|n| &n.kind);
            generated |= matches!(kind, Some(NodeKind::Gradient { .. }));
            let Some(NodeKind::Source { name }) = kind else {
                continue;
            };
            let image = sources
                .iter()
                .find(|s| s.name == name)
                .ok_or_else(|| CompositeError::MissingSource(name.clone()))?;
            let [w, h] = image.size;
            let pixels = w as usize * h as usize * 4;
            if w == 0 || h == 0 || w > limit || h > limit || image.rgba.len() != pixels {
                return Err(CompositeError::BadImage(name.clone(), w, h));
            }
            match size {
                Some(other) if other != image.size => {
                    return Err(CompositeError::SizeMismatch(other, image.size));
                }
                _ => size = Some(image.size),
            }
        }
        if size.is_none() && generated {
            // A graph that only generates images (a gradient) takes the size of the first image
            // the caller supplies: the render's.
            if let Some(image) = sources.first() {
                let [w, h] = image.size;
                if w == 0 || h == 0 || w > limit || h > limit {
                    return Err(CompositeError::BadImage(image.name.to_owned(), w, h));
                }
                size = Some(image.size);
            }
        }
        size.ok_or(CompositeError::NoSource)
    }

    pub(crate) fn texture(&self, size: [u32; 2]) -> Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("composite_image"),
            size: Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: TextureUsages::TEXTURE_BINDING
                | TextureUsages::STORAGE_BINDING
                | TextureUsages::COPY_SRC
                | TextureUsages::COPY_DST,
            view_formats: &[],
        })
    }

    /// A new texture holding `rgba`. Never taken from the pool: the upload happens before the
    /// passes of the evaluation, so a texture they still read must not be overwritten.
    pub(crate) fn upload(&self, size: [u32; 2], rgba: &[f32]) -> Texture {
        let texture = self.texture(size);
        let bytes: Vec<u8> = rgba
            .iter()
            .flat_map(|v| f32_to_f16(*v).to_le_bytes())
            .collect();
        self.queue.write_texture(
            texture.as_image_copy(),
            &bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size[0] * 8),
                rows_per_image: Some(size[1]),
            },
            Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
        );
        texture
    }
}
