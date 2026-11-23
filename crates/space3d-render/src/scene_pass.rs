//! The main pass of a frame: sky, objects (and their selection outlines), instanced meshes,
//! rings and, unless depth of field or fog redraws it later, the grid. For a data pass (see
//! `aov.rs`) the same objects are drawn with the pipelines of that pass, on a transparent
//! background, without sky, outline or grid.

use wgpu::{
    BindGroup, CommandEncoder, LoadOp, Operations, RenderPassColorAttachment,
    RenderPassDepthStencilAttachment, RenderPassDescriptor, RenderPipeline, StoreOp, TextureView,
};

use crate::gpu_mesh::GpuMesh;
use crate::instances::{Draw, InstanceBuffer};
use crate::mesh::DrawObject;
use crate::pipelines::Pipelines;
use crate::slots::ObjectSlots;

/// Linear clear colour, close to the UI's deepest background.
const CLEAR: wgpu::Color = wgpu::Color {
    r: 0.0056,
    g: 0.0065,
    b: 0.0098,
    a: 1.0,
};

/// Everything the main pass reads. Object `i` of `drawable` uses slot `i`, and instanced draw
/// `k` slot `drawable.len() + k`, each `stride` bytes apart.
pub(crate) struct ScenePass<'a> {
    pub pipelines: &'a Pipelines,
    pub globals: &'a BindGroup,
    pub materials: &'a BindGroup,
    pub shadow_maps: &'a BindGroup,
    pub slots: &'a ObjectSlots,
    pub stride: usize,
    pub instance_buffer: &'a InstanceBuffer,
    pub drawable: &'a [(&'a DrawObject, &'a GpuMesh)],
    /// For each of `drawable`, `None` to skip it or the level of detail to draw (see
    /// `perf::detail`).
    pub detail: &'a [Option<usize>],
    pub instanced: &'a [(&'a Draw, &'a GpuMesh)],
    /// Where the scene is drawn, and the reversed-Z depth it is tested against.
    pub color: &'a TextureView,
    pub depth: &'a TextureView,
    /// Draw the grid here (otherwise a later pass redraws it, sharp and unveiled).
    pub grid: bool,
    /// Draw a data pass instead of the picture, on this background.
    pub aov: Option<wgpu::Color>,
}

/// What a pass submitted.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Counts {
    pub draw_calls: u32,
    pub triangles: u64,
}

/// The pipelines a pass draws the objects with.
struct Set<'a> {
    mesh: &'a RenderPipeline,
    instanced: &'a RenderPipeline,
    planet: &'a RenderPipeline,
    star: &'a RenderPipeline,
    ring: &'a RenderPipeline,
}

impl ScenePass<'_> {
    fn offset(&self, slot: usize) -> u32 {
        u32::try_from(slot * self.stride).expect("object offset fits u32")
    }

    fn set(&self) -> Set<'_> {
        let p = self.pipelines;
        if self.aov.is_some() {
            let a = &p.aov;
            Set {
                mesh: &a.mesh,
                instanced: &a.instanced,
                planet: &a.planet,
                star: &a.star,
                ring: &a.ring,
            }
        } else {
            Set {
                mesh: &p.mesh,
                instanced: &p.instanced,
                planet: &p.planet,
                star: &p.star,
                ring: &p.ring,
            }
        }
    }

    /// Records the pass into `encoder` and says how much it draws.
    pub fn encode(&self, encoder: &mut CommandEncoder) -> Counts {
        let mut counts = Counts::default();
        let mut count = |draws: u32, indices: u32, instances: u32| {
            counts.draw_calls += draws;
            counts.triangles += u64::from(indices / 3) * u64::from(instances);
        };
        let pipelines = self.pipelines;
        let set = self.set();
        let clear = self.aov.unwrap_or(CLEAR);
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("viewport_pass"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: self.color,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(clear),
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: self.depth,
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
        pass.set_bind_group(0, self.globals, &[]);
        if self.aov.is_none() {
            pass.set_pipeline(&pipelines.sky);
            pass.draw(0..3, 0..1);
            count(1, 0, 0);
        }
        pass.set_bind_group(2, self.materials, &[]);
        pass.set_bind_group(3, self.shadow_maps, &[]);
        for outline in [false, true] {
            for (i, (object, mesh)) in self.drawable.iter().enumerate() {
                let Some(level) = self.detail[i] else {
                    continue;
                };
                if outline && (self.aov.is_some() || !object.selected) {
                    continue;
                }
                let mesh = mesh.level(level);
                pass.set_pipeline(
                    match (outline, object.planet.is_some(), object.star.is_some()) {
                        (true, _, _) => &pipelines.outline,
                        (false, true, _) => set.planet,
                        (false, false, true) => set.star,
                        (false, false, false) => set.mesh,
                    },
                );
                pass.set_bind_group(1, &self.slots.bind_group, &[self.offset(i)]);
                if !outline && (object.planet.is_some() || object.star.is_some()) {
                    // Spheres are impostors: one full-screen triangle, no mesh.
                    pass.draw(0..3, 0..1);
                    count(1, 0, 0);
                    continue;
                }
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
                count(1, mesh.index_count, 1);
            }
        }
        pass.set_pipeline(set.instanced);
        for (k, (draw, mesh)) in self.instanced.iter().enumerate() {
            let offset = self.offset(self.drawable.len() + k);
            pass.set_bind_group(1, &self.slots.bind_group, &[offset]);
            pass.set_vertex_buffer(0, mesh.vertices.slice(..));
            pass.set_vertex_buffer(1, self.instance_buffer.slice(draw.first, draw.count));
            pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..mesh.index_count, 0, 0..draw.count);
            count(1, mesh.index_count, draw.count);
        }
        // Rings are blended over the planets (and hidden by them where they pass behind).
        pass.set_pipeline(set.ring);
        for (i, (object, _)) in self.drawable.iter().enumerate() {
            if object.planet.is_none_or(|p| p.ring <= 0.0) {
                continue;
            }
            pass.set_bind_group(1, &self.slots.bind_group, &[self.offset(i)]);
            pass.draw(0..6, 0..1);
            count(1, 0, 0);
        }
        // The grid draws after opaque geometry so the depth test hides it behind objects.
        if self.grid {
            pass.set_pipeline(&pipelines.grid);
            pass.draw(0..3, 0..1);
            count(1, 0, 0);
        }
        drop(pass);
        counts
    }
}
