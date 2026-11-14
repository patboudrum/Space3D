//! The GPU path tracer: uploads a scene, then draws one sample of one tile per [`Render::step`].
//!
//! Every step is a short, bounded GPU job that is waited for before the next one, so the driver's
//! watchdog never sees a long dispatch (no TDR) and the caller can show progress or cancel
//! between steps. Steps run sample by sample over all the tiles, so the image can be read back
//! at any moment and is always unbiased (each pixel carries its own sample count).

use wgpu::util::DeviceExt;
use wgpu::{
    BindGroup, BindGroupEntry, BindGroupLayoutEntry, BindingType, Buffer, BufferBindingType,
    BufferUsages, ComputePipeline, Device, Queue, ShaderStages,
};

use crate::bvh::{Bvh, triangles};
use crate::scene::{MAX_LIGHTS, PtCamera, PtScene};
use crate::upload::{bytes, light_bytes, material_bytes, srgb8};

/// Why a render could not start or go on.
#[derive(Debug, thiserror::Error)]
pub enum PtError {
    /// The image has no pixels or is larger than the GPU allows.
    #[error("invalid image size {0} x {1}")]
    Size(u32, u32),
    /// The scene has more triangles than one buffer can hold.
    #[error("the scene is too large for the path tracer ({0} triangles)")]
    TooLarge(usize),
    /// Reading the image back from the GPU failed.
    #[error("cannot read the image back from the GPU")]
    Readback,
}

/// How to render.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderOptions {
    /// Image size in pixels.
    pub size: [u32; 2],
    /// Samples per pixel to draw.
    pub samples: u32,
    /// Side of a tile in pixels (one GPU job per tile and sample); `1..=4096`.
    pub tile: u32,
    /// Most bounces of a path (a path that leaves the scene ends earlier).
    pub bounces: u32,
    /// Seed of the random numbers: the same seed gives the same picture.
    pub seed: u32,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            size: [640, 360],
            samples: 64,
            tile: 256,
            bounces: 6,
            seed: 1,
        }
    }
}

/// Progress after a step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Progress {
    /// More to draw; the share done, `0..1`.
    Running(f32),
    /// Every sample of every tile is drawn.
    Done,
}

/// The compiled tracer: create once, then [`Self::begin`] renders.
pub struct PathTracer {
    device: Device,
    queue: Queue,
    pipeline: ComputePipeline,
}

const PARAMS_SIZE: u64 = 7 * 16;

fn storage(binding: u32, read_only: bool) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::COMPUTE,
        ty: BindingType::Buffer {
            ty: BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

impl PathTracer {
    /// Compiles the shader and creates the pipeline.
    pub fn new(device: &Device, queue: &Queue) -> Self {
        let source = include_str!("../../../shaders/pathtrace.wgsl");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("pathtrace"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let uniform = BindGroupLayoutEntry {
            binding: 0,
            visibility: ShaderStages::COMPUTE,
            ty: BindingType::Buffer {
                ty: BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("pathtrace_layout"),
            entries: &[
                uniform,
                storage(1, true),
                storage(2, true),
                storage(3, true),
                storage(4, true),
                storage(5, false),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pathtrace_pipeline_layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("pathtrace"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        Self {
            device: device.clone(),
            queue: queue.clone(),
            pipeline,
        }
    }

    /// Builds the BVH of `scene`, uploads everything and returns the render, ready to
    /// [`Render::step`]. Nothing is drawn yet.
    pub fn begin(
        &self,
        scene: &PtScene,
        camera: &PtCamera,
        options: &RenderOptions,
    ) -> Result<Render, PtError> {
        let [w, h] = options.size;
        let limit = self.device.limits().max_texture_dimension_2d;
        if w == 0 || h == 0 || w > limit || h > limit {
            return Err(PtError::Size(w, h));
        }
        let tris = triangles(scene, camera.eye);
        if tris.len() > (1 << 24) {
            return Err(PtError::TooLarge(tris.len()));
        }
        let bvh = Bvh::build(tris);
        let make = |label, data: &[u8], usage| {
            // A storage binding may not be empty.
            let padded = [data, &[0u8; 64][..]].concat();
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents: if data.is_empty() { &padded } else { data },
                    usage,
                })
        };
        let nodes = make("pt_nodes", &bvh.node_bytes(), BufferUsages::STORAGE);
        let tri_buffer = make("pt_tris", &bvh.tri_bytes(), BufferUsages::STORAGE);
        let materials = make(
            "pt_materials",
            &material_bytes(&scene.materials),
            BufferUsages::STORAGE,
        );
        let lights = &scene.lights[..scene.lights.len().min(MAX_LIGHTS)];
        let light_buffer = make(
            "pt_lights",
            &light_bytes(lights, camera),
            BufferUsages::STORAGE,
        );
        let accum = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("pt_accum"),
            size: u64::from(w) * u64::from(h) * 16,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let params = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("pt_params"),
            size: PARAMS_SIZE,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("pt_bind"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: params.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: nodes.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: tri_buffer.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 3,
                    resource: materials.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 4,
                    resource: light_buffer.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 5,
                    resource: accum.as_entire_binding(),
                },
            ],
        });
        let tile = options.tile.clamp(1, 4096);
        let tiles = [w.div_ceil(tile), h.div_ceil(tile)];
        let mut base = Vec::with_capacity(PARAMS_SIZE as usize);
        let aspect = f64::from(w) / f64::from(h);
        let tan = (camera.fov_y * 0.5).tan();
        for (v, k) in [
            (camera.right, tan * aspect),
            (camera.up, tan),
            (camera.forward, 0.0),
        ] {
            base.extend(bytes(&[v.x as f32, v.y as f32, v.z as f32, k as f32]));
        }
        base.extend(bytes(&[scene.sky[0], scene.sky[1], scene.sky[2], 0.0]));
        Ok(Render {
            device: self.device.clone(),
            queue: self.queue.clone(),
            pipeline: self.pipeline.clone(),
            bind,
            params,
            accum,
            base,
            options: *options,
            light_count: lights.len() as u32,
            node_count: bvh.nodes.len() as u32,
            tiles,
            step: 0,
            triangles: bvh.tris.len(),
        })
    }
}

/// One render in progress: an accumulation buffer and the next tile / sample to draw.
pub struct Render {
    device: Device,
    queue: Queue,
    pipeline: ComputePipeline,
    bind: BindGroup,
    params: Buffer,
    accum: Buffer,
    /// The first three `vec4` of the parameters (camera) and the sky: constant.
    base: Vec<u8>,
    options: RenderOptions,
    light_count: u32,
    node_count: u32,
    tiles: [u32; 2],
    step: u32,
    triangles: usize,
}

impl Render {
    /// Triangles in the scene.
    pub fn triangle_count(&self) -> usize {
        self.triangles
    }

    /// Number of steps in all (one per tile and sample).
    pub fn total_steps(&self) -> u32 {
        self.tiles[0] * self.tiles[1] * self.options.samples
    }

    /// Complete samples per pixel drawn so far (tiles are drawn sample after sample).
    pub fn samples_done(&self) -> u32 {
        self.step / (self.tiles[0] * self.tiles[1])
    }

    /// Draws one sample of the next tile.
    pub fn step(&mut self) -> Progress {
        let total = self.total_steps();
        if self.step >= total {
            return Progress::Done;
        }
        let per_sample = self.tiles[0] * self.tiles[1];
        let (sample, tile) = (self.step / per_sample, self.step % per_sample);
        let [w, h] = self.options.size;
        let side = self.options.tile.clamp(1, 4096);
        let (x0, y0) = ((tile % self.tiles[0]) * side, (tile / self.tiles[0]) * side);
        let (tw, th) = (side.min(w - x0), side.min(h - y0));
        let mut params = self.base.clone();
        for v in [
            x0,
            y0,
            tw,
            th,
            w,
            h,
            sample,
            self.options.seed,
            self.options.bounces,
            self.light_count,
            self.node_count,
            0,
        ] {
            params.extend(v.to_le_bytes());
        }
        self.queue.write_buffer(&self.params, 0, &params);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("pt_step"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("pt_step"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.dispatch_workgroups(tw.div_ceil(8), th.div_ceil(8), 1);
        }
        self.queue.submit([encoder.finish()]);
        // Wait for this job alone: GPU jobs stay short and the caller regains control.
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        self.step += 1;
        if self.step >= total {
            Progress::Done
        } else {
            Progress::Running(self.step as f32 / total as f32)
        }
    }

    /// Runs every remaining step.
    pub fn finish(&mut self) {
        while self.step() != Progress::Done {}
    }

    /// The image so far: linear RGBA (alpha 1), row by row from the top; pixels not yet drawn
    /// are black.
    pub fn read_linear(&self) -> Result<Vec<[f32; 4]>, PtError> {
        let size = self.accum.size();
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("pt_readback"),
            size,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("pt_readback"),
            });
        encoder.copy_buffer_to_buffer(&self.accum, 0, &staging, 0, size);
        self.queue.submit([encoder.finish()]);
        let (sender, receiver) = std::sync::mpsc::channel();
        staging.map_async(wgpu::MapMode::Read, .., move |r| {
            let _ = sender.send(r);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|_| PtError::Readback)?;
        receiver
            .recv()
            .map_err(|_| PtError::Readback)?
            .map_err(|_| PtError::Readback)?;
        let mapped = staging
            .get_mapped_range(..)
            .map_err(|_| PtError::Readback)?;
        let pixels = mapped
            .as_chunks::<16>()
            .0
            .iter()
            .map(|c| {
                let f = |i: usize| f32::from_le_bytes([c[i], c[i + 1], c[i + 2], c[i + 3]]);
                let n = f(12).max(1.0);
                [f(0) / n, f(4) / n, f(8) / n, 1.0]
            })
            .collect();
        Ok(pixels)
    }

    /// The image so far as 8-bit sRGB RGBA (values above 1 are clipped).
    pub fn read_srgb8(&self) -> Result<Vec<u8>, PtError> {
        Ok(srgb8(&self.read_linear()?))
    }
}
