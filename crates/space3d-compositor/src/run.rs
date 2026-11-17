//! The state of one evaluation: the textures of the nodes run so far and the pool of spare ones.

use std::collections::HashMap;

use wgpu::{BindGroupEntry, BindingResource, BufferUsages, ComputePipeline, Texture};

use crate::gpu::{Compositor, PARAMS, TILE};
use crate::graph::NodeId;

mod depth;
mod glare;
mod grade;
mod gradient;
mod lens;
mod lut;
mod mask;
mod paint;

pub(crate) use gradient::pipeline as gradient_pipeline;
pub(crate) use paint::pipeline as paint_pipeline;

/// The state of one evaluation.
pub(crate) struct Run<'a> {
    pub(crate) compositor: &'a Compositor,
    pub(crate) size: [u32; 2],
    pub(crate) encoder: wgpu::CommandEncoder,
    /// Textures nobody reads any more, ready to be written again.
    pool: Vec<Texture>,
    /// Never written: what an unconnected input reads (new textures start black).
    black: Option<Texture>,
    pub(crate) results: HashMap<NodeId, Texture>,
    /// How many inputs still wait for the result of a node.
    pub(crate) uses: HashMap<NodeId, usize>,
}

impl<'a> Run<'a> {
    pub(crate) fn new(compositor: &'a Compositor, size: [u32; 2]) -> Self {
        Self {
            compositor,
            size,
            encoder: compositor
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("composite"),
                }),
            pool: Vec::new(),
            black: None,
            results: HashMap::new(),
            uses: HashMap::new(),
        }
    }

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
    pub(crate) fn hand_over(&mut self, from: Option<NodeId>) -> Texture {
        let texture = self.input(from);
        if let Some(id) = from {
            // The result leaves the pool's reach: only the count goes down.
            *self.uses.get_mut(&id).expect("counted") -= 1;
        }
        texture
    }

    /// One compute pass writing a (recycled or new) texture, reading one or two inputs.
    pub(crate) fn pass(
        &mut self,
        pipeline: &ComputePipeline,
        params: [f32; PARAMS],
        inputs: &[Option<NodeId>],
    ) -> Texture {
        // A one-input node reads its input through both slots.
        let src_a = self.input(inputs[0]);
        let src_b = inputs
            .get(1)
            .map_or_else(|| src_a.clone(), |b| self.input(*b));
        let out = self.dispatch(pipeline, params, &src_a, &src_b);
        for from in inputs {
            self.release(*from);
        }
        out
    }

    /// Gives a texture back to the pool. Only once nothing reads it any more.
    fn recycle(&mut self, texture: Texture) {
        self.pool.push(texture);
    }

    /// One compute pass reading two textures and writing a recycled or new one.
    pub(crate) fn dispatch(
        &mut self,
        pipeline: &ComputePipeline,
        params: [f32; PARAMS],
        src_a: &Texture,
        src_b: &Texture,
    ) -> Texture {
        self.dispatch_with(pipeline, params, src_a, src_b, None)
    }

    /// Like [`Self::dispatch`], with a third texture bound as binding 4: a 3D table (the
    /// pipeline then has to come with the compositor's `lut_layout`) or a 2D mask image (with
    /// the mask pipelines' layout).
    pub(crate) fn dispatch_with(
        &mut self,
        pipeline: &ComputePipeline,
        params: [f32; PARAMS],
        src_a: &Texture,
        src_b: &Texture,
        table: Option<&Texture>,
    ) -> Texture {
        let size = self.size;
        let out = self
            .pool
            .pop()
            .unwrap_or_else(|| self.compositor.texture(size));
        let device = &self.compositor.device;
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("composite_params"),
            size: (PARAMS * 4) as u64,
            usage: BufferUsages::UNIFORM,
            mapped_at_creation: true,
        });
        let bytes: Vec<u8> = params.iter().flat_map(|v| v.to_le_bytes()).collect();
        uniform
            .get_mapped_range_mut(..)
            .expect("mapped at creation")
            .copy_from_slice(&bytes);
        uniform.unmap();
        let views = [src_a, src_b, &out].map(|t| t.create_view(&Default::default()));
        let table_view = table.map(|t| t.create_view(&Default::default()));
        let mut entries = vec![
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
        ];
        if let Some(view) = &table_view {
            entries.push(BindGroupEntry {
                binding: 4,
                resource: BindingResource::TextureView(view),
            });
        }
        let layout = match table.map(Texture::dimension) {
            Some(wgpu::TextureDimension::D3) => &self.compositor.lut_layout,
            Some(_) => &self.compositor.mask.layout,
            None => &self.compositor.layout,
        };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("composite_group"),
            layout,
            entries: &entries,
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
        out
    }
}
