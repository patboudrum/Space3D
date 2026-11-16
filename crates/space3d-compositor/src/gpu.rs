//! GPU evaluation: one compute pass per node, on `rgba16float` textures.

use std::collections::HashMap;

use wgpu::{
    BindGroupEntry, BindGroupLayoutEntry, BindingResource, BindingType, BufferUsages,
    ComputePipeline, Device, Extent3d, Queue, ShaderStages, StorageTextureAccess, Texture,
    TextureFormat, TextureSampleType, TextureUsages, TextureViewDimension,
};

use crate::error::CompositeError;
use crate::graph::{Graph, NodeId};
use crate::half::f32_to_f16;
use crate::kind::{BlendMode, NodeKind};
use crate::readback::Evaluated;

const FORMAT: TextureFormat = TextureFormat::Rgba16Float;
const TILE: u32 = 8;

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

/// Evaluates [`Graph`]s on the GPU.
pub struct Compositor {
    device: Device,
    queue: Queue,
    layout: wgpu::BindGroupLayout,
    exposure: ComputePipeline,
    saturation: ComputePipeline,
    blend: ComputePipeline,
}

fn texture_entry(binding: u32) -> BindGroupLayoutEntry {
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
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("composite_layout"),
            entries: &[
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
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("composite_pipeline_layout"),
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
        Self {
            device: device.clone(),
            queue: queue.clone(),
            layout,
            exposure: make("exposure"),
            saturation: make("saturation"),
            blend: make("blend"),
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
        let mut run = Run {
            compositor: self,
            size,
            encoder: self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("composite"),
                }),
            pool: Vec::new(),
            black: None,
            results: HashMap::new(),
            uses: HashMap::new(),
        };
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
                NodeKind::Exposure { stops } => run.pass(&self.exposure, [*stops, 0.0], &[a]),
                NodeKind::Saturation { amount } => run.pass(&self.saturation, [*amount, 0.0], &[a]),
                NodeKind::Mix { mode, factor } => {
                    let mode = BlendMode::ALL.iter().position(|m| m == mode).unwrap_or(0);
                    run.pass(&self.blend, [*factor, mode as f32], &[a, b])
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
        for id in order {
            let Some(NodeKind::Source { name }) = graph.node(*id).map(|n| &n.kind) else {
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
        size.ok_or(CompositeError::NoSource)
    }

    fn texture(&self, size: [u32; 2]) -> Texture {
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
    fn upload(&self, size: [u32; 2], rgba: &[f32]) -> Texture {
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

/// The state of one evaluation.
struct Run<'a> {
    compositor: &'a Compositor,
    size: [u32; 2],
    encoder: wgpu::CommandEncoder,
    /// Textures nobody reads any more, ready to be written again.
    pool: Vec<Texture>,
    /// Never written: what an unconnected input reads (new textures start black).
    black: Option<Texture>,
    results: HashMap<NodeId, Texture>,
    /// How many inputs still wait for the result of a node.
    uses: HashMap<NodeId, usize>,
}

impl Run<'_> {
    fn black(&mut self) -> Texture {
        let size = self.size;
        let compositor = self.compositor;
        self.black
            .get_or_insert_with(|| compositor.texture(size))
            .clone()
    }

    fn input(&mut self, from: Option<NodeId>) -> Texture {
        match from {
            Some(id) => self.results[&id].clone(),
            None => self.black(),
        }
    }

    /// Notes that an input of the node being run was read; the texture of a node nobody else
    /// reads goes back to the pool.
    fn release(&mut self, from: Option<NodeId>) {
        let Some(id) = from else { return };
        let left = self.uses.get_mut(&id).expect("counted");
        *left -= 1;
        if *left == 0
            && let Some(texture) = self.results.remove(&id)
        {
            self.pool.push(texture);
        }
    }

    /// The output node: its result is the texture of its input.
    fn hand_over(&mut self, from: Option<NodeId>) -> Texture {
        let texture = self.input(from);
        if let Some(id) = from {
            // The result leaves the pool's reach: only the count goes down.
            *self.uses.get_mut(&id).expect("counted") -= 1;
        }
        texture
    }

    /// One compute pass writing a (recycled or new) texture, reading one or two inputs.
    fn pass(
        &mut self,
        pipeline: &ComputePipeline,
        params: [f32; 2],
        inputs: &[Option<NodeId>],
    ) -> Texture {
        let size = self.size;
        let out = self
            .pool
            .pop()
            .unwrap_or_else(|| self.compositor.texture(size));
        // A one-input node reads its input through both slots.
        let src_a = self.input(inputs[0]);
        let src_b = inputs
            .get(1)
            .map_or_else(|| src_a.clone(), |b| self.input(*b));
        let device = &self.compositor.device;
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("composite_params"),
            size: 32,
            usage: BufferUsages::UNIFORM,
            mapped_at_creation: true,
        });
        let mut values = [0.0f32; 8];
        values[..2].copy_from_slice(&params);
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        uniform
            .get_mapped_range_mut(..)
            .expect("mapped at creation")
            .copy_from_slice(&bytes);
        uniform.unmap();
        let views = [&src_a, &src_b, &out].map(|t| t.create_view(&Default::default()));
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("composite_group"),
            layout: &self.compositor.layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(&views[0]),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::TextureView(&views[1]),
                },
                BindGroupEntry {
                    binding: 3,
                    resource: BindingResource::TextureView(&views[2]),
                },
            ],
        });
        {
            let mut pass = self
                .encoder
                .begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("composite_pass"),
                    timestamp_writes: None,
                });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(size[0].div_ceil(TILE), size[1].div_ceil(TILE), 1);
        }
        for from in inputs {
            self.release(*from);
        }
        out
    }
}
