//! High-resolution export: the image is drawn tile by tile, each tile through its window of the
//! whole image's frustum, so the memory it takes is that of one tile, not of the image.
//!
//! Every tile is drawn with a margin (screen-space effects such as ambient occlusion, the depth of
//! field and the bloom look around a pixel) and `samples` times with the projection shifted by a
//! fraction of a pixel; the samples are averaged (in linear light) to anti-alias. The finished
//! tiles of a row are written to `out` as raw RGBA rows, so the whole image never exists in memory.
//!
//! The export is a job that [`ViewportRenderer::step_export`] advances by one drawn sample, so the
//! caller can keep its interface alive, show the progress, and drop the job to cancel. The job
//! keeps its own copy of the settings and of the scene, whatever the live view does meanwhile.

use std::io::Write;

use super::ViewportRenderer;
use super::tiles::{Plan, linear_to_srgb, read_back, srgb_to_linear};
use crate::camera::Camera;
use crate::instances::InstanceBatch;
use crate::lights::DrawLight;
use crate::material::MaterialParams;
use crate::mesh::DrawObject;
use crate::pass::{Pass, depth_codes};
use crate::postfx::PostFx;
use crate::target::Target;
use crate::volumes::DrawVolume;
use crate::window::Window;
use space3d_spacekit::{
    AoParams, FogParams, LensParams, PostParams, ShadowParams, WorldParams, taa_jitter,
};

/// Largest side of an exported image, in pixels.
pub const MAX_SIDE: u32 = 16_384;
/// Most samples per pixel (the jitter sequence has 8 distinct positions).
pub const MAX_SAMPLES: u32 = 8;
/// Smallest margin around a tile, in pixels: the reach of the bloom and the occlusion.
const MIN_MARGIN: u32 = 128;
/// Tiles start on multiples of this, so the bloom's levels line up from one tile to the next.
pub(super) const GRID: u32 = 64;

/// What to export.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportOptions {
    /// Size of the image in pixels (`1..=`[`MAX_SIDE`] on each side).
    pub size: [u32; 2],
    /// Largest tile drawn at once, margin excluded (the GPU memory in use grows with its square).
    pub tile: u32,
    /// Samples per pixel, `1..=`[`MAX_SAMPLES`]: 1 is the image as drawn, more anti-alias. The
    /// data passes (depth, normal, ID) are always drawn once.
    pub samples: u32,
    /// Which image to draw.
    pub pass: Pass,
}

impl ExportOptions {
    /// An export of the picture at `size` pixels with the defaults: tiles of 2048, 8 samples.
    pub fn new(size: [u32; 2]) -> Self {
        Self {
            size,
            tile: 2048,
            samples: MAX_SAMPLES,
            pass: Pass::Beauty,
        }
    }
}

/// Why an export could not start or go on.
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    /// The image is empty or too large.
    #[error("image size {0}x{1} is not valid (1 to {MAX_SIDE} pixels per side)")]
    Size(u32, u32),
    /// Samples out of range.
    #[error("{0} samples per pixel is not valid (1 to {MAX_SAMPLES})")]
    Samples(u32),
    /// The GPU cannot draw a tile (and its margin) that small.
    #[error("the GPU's textures are too small for tiles with their margin ({0} pixels)")]
    Limits(u32),
    /// The tile could not be read back from the GPU.
    #[error("cannot read the tile back from the GPU")]
    Readback,
    /// The image could not be written.
    #[error("cannot write the image: {0}")]
    Io(#[from] std::io::Error),
}

/// Where an export stands after a step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExportStatus {
    /// Still drawing; the share done, `0..1`.
    Running(f32),
    /// Every row was written: call [`Export::finish`].
    Done,
}

/// The settings of the renderer that an export keeps for itself.
struct Settings {
    materials: Vec<MaterialParams>,
    world: WorldParams,
    lights: Vec<DrawLight>,
    lens: LensParams,
    fog: FogParams,
    volumes: Vec<DrawVolume>,
    shadows: ShadowParams,
    ao: AoParams,
    post: PostParams,
}

impl Settings {
    /// Exchanges them with the renderer's.
    fn swap(&mut self, r: &mut ViewportRenderer) {
        std::mem::swap(&mut self.materials, &mut r.materials);
        std::mem::swap(&mut self.world, &mut r.world);
        std::mem::swap(&mut self.lights, &mut r.lights);
        std::mem::swap(&mut self.lens, &mut r.lens);
        std::mem::swap(&mut self.fog, &mut r.fog);
        std::mem::swap(&mut self.volumes, &mut r.volumes);
        std::mem::swap(&mut self.shadows, &mut r.shadows);
        std::mem::swap(&mut self.ao, &mut r.ao);
        std::mem::swap(&mut self.post, &mut r.post);
    }
}

/// An export in progress; see [`ViewportRenderer::begin_export`].
pub struct Export<W: Write> {
    plan: Plan,
    pass: Pass,
    samples: u32,
    out: W,
    camera: Camera,
    objects: Vec<DrawObject>,
    batches: Vec<InstanceBatch>,
    settings: Settings,
    target: Option<Target>,
    post_fx: PostFx,
    /// Next tile (row-major) and next sample of it.
    tile: u32,
    sample: u32,
    /// Sum of the samples of the tile, in linear light (RGB) and alpha, row by row.
    sum: Vec<f32>,
    /// The tiles of the current row, as written to `out`: the width of the image, one tile high.
    strip: Vec<u8>,
    done: bool,
}

impl<W: Write> Export<W> {
    /// Ends the export and gives back the output, to finish the file.
    pub fn finish(self) -> W {
        self.out
    }

    /// Size in pixels of the tiles that are drawn, margin included.
    pub fn tile_target(&self) -> [u32; 2] {
        self.plan.target()
    }

    /// Number of tiles across and down.
    pub fn tiles(&self) -> [u32; 2] {
        self.plan.count
    }
}

impl ViewportRenderer {
    /// Starts exporting `scene` (a camera, objects and instanced batches, kept by the job) as an
    /// image of `options.size`, written to `out` as raw 8-bit RGBA rows, top to bottom. The meshes
    /// the scene refers to must stay uploaded until the job is done, and the settings of the
    /// renderer (world, lights, lens, fog, shadows, occlusion, bloom) are those of now.
    ///
    /// # Errors
    /// An invalid size or sample count, or a GPU whose textures are too small.
    pub fn begin_export<W: Write>(
        &mut self,
        options: &ExportOptions,
        scene: (Camera, Vec<DrawObject>, Vec<InstanceBatch>),
        out: W,
    ) -> Result<Export<W>, ExportError> {
        let [w, h] = options.size;
        if !(1..=MAX_SIDE).contains(&w) || !(1..=MAX_SIDE).contains(&h) {
            return Err(ExportError::Size(w, h));
        }
        if !(1..=MAX_SAMPLES).contains(&options.samples) {
            return Err(ExportError::Samples(options.samples));
        }
        let (camera, objects, batches) = scene;
        // The depth of field blurs as far as its largest circle: the margin covers it.
        let blur = if self.lens.dof {
            let cap = crate::dof::lens_uniform(&self.lens, camera.distance, h as f32).cap_px;
            cap.ceil() as u32 + 2
        } else {
            0
        };
        let margin = MIN_MARGIN.max(blur).next_multiple_of(GRID);
        let limit = self.device.limits().max_texture_dimension_2d;
        let plan = Plan::new(options.size, options.tile, margin, limit)?;
        let [tw, th] = plan.target();
        let target = Target::new(&self.device, &self.pipelines, [tw, th]);
        // Anti-aliasing is the average of the samples: the temporal one stays out of it.
        let post = PostParams {
            taa: false,
            ..self.post
        };
        let settings = Settings {
            materials: self.materials.clone(),
            world: self.world,
            lights: self.lights.clone(),
            lens: self.lens,
            fog: self.fog,
            volumes: self.volumes.clone(),
            shadows: self.shadows,
            ao: self.ao,
            post,
        };
        Ok(Export {
            plan,
            pass: options.pass,
            samples: options.pass.samples(options.samples),
            out,
            camera,
            objects,
            batches,
            settings,
            target: Some(target),
            post_fx: PostFx::default(),
            tile: 0,
            sample: 0,
            sum: Vec::new(),
            strip: vec![0; w as usize * plan.tile[1] as usize * options.pass.bytes_per_pixel()],
            done: false,
        })
    }

    /// Draws one more sample of the export (and, when it was the last of a tile, stores the tile;
    /// of a row, writes the row). Blocks until the GPU has finished that sample.
    ///
    /// # Errors
    /// The GPU read-back or the output failed; the job is then of no further use.
    pub fn step_export<W: Write>(
        &mut self,
        job: &mut Export<W>,
    ) -> Result<ExportStatus, ExportError> {
        if job.done {
            return Ok(ExportStatus::Done);
        }
        let plan = job.plan;
        let [cols, _] = plan.count;
        let index = [job.tile % cols, job.tile / cols];
        let (origin, size) = plan.rect(index);
        let margin = plan.margin;
        let window = Window {
            full: plan.full,
            origin: [0, 1].map(|a| origin[a] as i32 - margin[a] as i32),
            jitter: if job.samples == 1 {
                [0.0; 2]
            } else {
                taa_jitter(job.sample)
            },
            sample: job.sample,
        };
        // The job's target, settings and (empty) post-processing history stand in for the live
        // view's while the tile is drawn.
        self.window = Some(window);
        self.pass = job.pass;
        // The grid is an editing aid: it is not part of the picture.
        let grid = std::mem::replace(&mut self.grid, false);
        std::mem::swap(&mut self.target, &mut job.target);
        std::mem::swap(&mut self.post_fx, &mut job.post_fx);
        job.settings.swap(self);
        self.render_instanced(&job.camera, &job.objects, &job.batches);
        job.settings.swap(self);
        std::mem::swap(&mut self.post_fx, &mut job.post_fx);
        std::mem::swap(&mut self.target, &mut job.target);
        self.window = None;
        self.grid = grid;
        self.pass = Pass::Beauty;

        let target = job.target.as_ref().expect("export target");
        let rect = (margin, size);
        let pixels = if job.pass == Pass::Depth {
            let depth = (&target.depth, wgpu::TextureAspect::DepthOnly);
            let raw = read_back(&self.device, &self.queue, depth, rect)?;
            depth_codes(&raw, job.camera.near() as f32)
        } else {
            let color = (&target.color, wgpu::TextureAspect::All);
            read_back(&self.device, &self.queue, color, rect)?
        };
        job.accumulate(&pixels, size);
        job.sample += 1;
        if job.sample == job.samples {
            job.store_tile(origin, size);
            job.sample = 0;
            job.tile += 1;
            if index[0] + 1 == cols {
                job.write_row(size[1])?;
            }
        }
        let total = plan.count[0] * plan.count[1];
        if job.tile == total {
            job.done = true;
            job.out.flush()?;
            return Ok(ExportStatus::Done);
        }
        let steps = (job.tile * job.samples + job.sample) as f32;
        Ok(ExportStatus::Running(steps / (total * job.samples) as f32))
    }
}

impl<W: Write> Export<W> {
    /// Adds a sample of the current tile.
    fn accumulate(&mut self, rgba: &[u8], size: [u32; 2]) {
        let len = size[0] as usize * size[1] as usize * 4;
        if self.samples == 1 {
            // A single sample is stored as drawn (whatever the pixel): no round trip through
            // linear light.
            self.sum = rgba.iter().map(|&b| f32::from(b)).collect();
            return;
        }
        if self.sample == 0 {
            self.sum.clear();
            self.sum.resize(len, 0.0);
        }
        let table = srgb_to_linear();
        for (sum, px) in self
            .sum
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(rgba.as_chunks::<4>().0)
        {
            for c in 0..3 {
                sum[c] += table[usize::from(px[c])];
            }
            sum[3] += f32::from(px[3]);
        }
    }

    /// Averages the samples of the finished tile into the strip.
    fn store_tile(&mut self, origin: [u32; 2], size: [u32; 2]) {
        let bpp = self.pass.bytes_per_pixel();
        let [w, h] = size.map(|v| v as usize);
        let stride = self.plan.full[0] as usize * bpp;
        let n = self.samples as f32;
        for row in 0..h {
            let dst = &mut self.strip[row * stride + origin[0] as usize * bpp..][..w * bpp];
            let src = &self.sum[row * w * bpp..][..w * bpp];
            if self.samples == 1 {
                dst.iter_mut().zip(src).for_each(|(d, s)| *d = *s as u8);
                continue;
            }
            for (d, s) in dst
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(src.as_chunks::<4>().0)
            {
                for c in 0..3 {
                    d[c] = linear_to_srgb(s[c] / n);
                }
                d[3] = (s[3] / n + 0.5) as u8;
            }
        }
    }

    /// Writes the `rows` rows of the strip that belong to the image.
    fn write_row(&mut self, rows: u32) -> Result<(), ExportError> {
        let bytes = self.plan.full[0] as usize * rows as usize * self.pass.bytes_per_pixel();
        self.out.write_all(&self.strip[..bytes])?;
        Ok(())
    }
}
