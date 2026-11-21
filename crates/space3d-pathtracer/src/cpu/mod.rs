//! The CPU path tracer: the fallback for machines whose GPU cannot run the compute tracer
//! (no compute, too few storage buffers, a software rasteriser too slow to be of use).
//!
//! It reads the same [`PtScene`], [`PtCamera`] and [`RenderOptions`] as the GPU tracer and gives
//! the same results ([`Snapshot`], linear image, guides), so the denoiser and the application do
//! not care which one drew. It follows the GPU's surface model (`surface.rs`), lamps, smooth
//! normals and sky, but not everything: [`limits`] lists what a scene asks for that it
//! ignores, so the interface can tell the user. Rows are traced in parallel (rayon); one
//! [`CpuRender::step`] draws one sample of a band of `options.tile` rows, short enough to
//! cancel between steps, like the GPU's tiles.

mod base_map;
mod path;
mod surface;
mod trace;

use rayon::prelude::*;

use self::path::{Rng, World};
use crate::Features;
use crate::bvh::{Bvh, triangles};
use crate::material::PtMaterial;
use crate::readback::{PIXEL_BYTES, Snapshot, features_from_raw, linear_from_raw};
use crate::scene::{PtCamera, PtScene};
use crate::tracer::{Progress, PtError, RenderOptions};
use crate::upload::{light_record, srgb8};

/// Floats per pixel of the accumulation: the layout the GPU's buffer has (`readback.rs`).
const FLOATS: usize = (PIXEL_BYTES / 4) as usize;

/// Something a scene uses that the CPU tracer does not draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpuLimit {
    /// Planets and their rings.
    Planets,
    /// Stars.
    Stars,
    /// The fog.
    Fog,
    /// Local volumes.
    Volumes,
    /// The world's nebula (the sky stays a flat colour).
    Nebula,
    /// Clear coat, hull layers, checker or a patterned emission map (the emission map counts
    /// as its mean).
    SurfaceLayers,
}

/// What `scene` asks for that [`CpuRender`] leaves out (empty: it draws the whole scene).
pub fn limits(scene: &PtScene) -> Vec<CpuLimit> {
    let layered = |m: &PtMaterial| {
        m.clearcoat > 0.0
            || m.checker
            || m.hull != crate::PtHull::OFF
            || m.emission_map.pattern != 0
    };
    [
        (!scene.planets.is_empty(), CpuLimit::Planets),
        (!scene.stars.is_empty(), CpuLimit::Stars),
        (scene.fog.enabled, CpuLimit::Fog),
        (!scene.volumes.is_empty(), CpuLimit::Volumes),
        (scene.world.is_some(), CpuLimit::Nebula),
        (scene.materials.iter().any(layered), CpuLimit::SurfaceLayers),
    ]
    .into_iter()
    .filter_map(|(used, limit)| used.then_some(limit))
    .collect()
}

/// A render in progress on the CPU: an accumulation buffer and the next band / sample.
pub struct CpuRender {
    world: World,
    /// Camera basis (relative to the eye), scaled by the half field of view: `right * tan * aspect`,
    /// `up * tan`, `forward`.
    camera: [glam::Vec3; 3],
    options: RenderOptions,
    accum: Vec<f32>,
    bands: u32,
    step: u32,
    triangles: usize,
}

impl CpuRender {
    /// Builds the BVH of `scene` and returns the render, ready to [`Self::step`]. Nothing is
    /// drawn yet.
    pub fn begin(
        scene: &PtScene,
        camera: &PtCamera,
        options: &RenderOptions,
    ) -> Result<Self, PtError> {
        let [w, h] = options.size;
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 1 << 28 {
            return Err(PtError::Size(w, h));
        }
        let tris = triangles(scene, camera.eye);
        if tris.len() > 1 << 24 {
            return Err(PtError::TooLarge(tris.len()));
        }
        let triangles = tris.len();
        let materials = std::iter::once(PtMaterial::DEFAULT)
            .chain(scene.materials.iter().copied())
            .collect();
        let world = World {
            bvh: Bvh::build(tris),
            materials,
            images: scene.images.clone(),
            lights: scene
                .lights
                .iter()
                .filter_map(|l| light_record(l, camera))
                .collect(),
            sky: scene.sky.into(),
            bounces: options.bounces,
        };
        let tan = (camera.fov_y * 0.5).tan();
        let aspect = f64::from(w) / f64::from(h);
        let basis = [
            camera.right * (tan * aspect),
            camera.up * tan,
            camera.forward,
        ]
        .map(|v| v.as_vec3());
        let tile = options.tile.clamp(1, 4096);
        Ok(Self {
            world,
            camera: basis,
            options: *options,
            accum: vec![0.0; w as usize * h as usize * FLOATS],
            bands: h.div_ceil(tile),
            step: 0,
            triangles,
        })
    }

    /// Triangles in the scene.
    pub fn triangle_count(&self) -> usize {
        self.triangles
    }

    /// Number of steps in all (one per band and sample).
    pub fn total_steps(&self) -> u32 {
        self.bands * self.options.samples
    }

    /// Complete samples per pixel drawn so far.
    pub fn samples_done(&self) -> u32 {
        self.step / self.bands
    }

    /// Draws one sample of the next band of rows.
    pub fn step(&mut self) -> Progress {
        let total = self.total_steps();
        if self.step >= total {
            return Progress::Done;
        }
        let (sample, band) = (self.step / self.bands, self.step % self.bands);
        let [w, h] = self.options.size;
        let tile = self.options.tile.clamp(1, 4096);
        let (y0, y1) = (band * tile, ((band + 1) * tile).min(h));
        let row = w as usize * FLOATS;
        let (world, camera, seed) = (&self.world, &self.camera, self.options.seed);
        self.accum[y0 as usize * row..y1 as usize * row]
            .par_chunks_mut(row)
            .enumerate()
            .for_each(|(k, pixels)| {
                let py = y0 + k as u32;
                for (px, acc) in pixels.as_chunks_mut::<FLOATS>().0.iter_mut().enumerate() {
                    let mut rng = Rng::for_pixel(px as u32 + py * w, sample, seed);
                    let (jx, jy) = (rng.next(), rng.next());
                    let x = (px as f32 + jx) / w as f32 * 2.0 - 1.0;
                    let y = 1.0 - (py as f32 + jy) / h as f32 * 2.0;
                    let dir = (camera[2] + camera[0] * x + camera[1] * y).normalize();
                    let s = world.radiance(dir, &mut rng);
                    let luma = surface::luma(s.color);
                    for (a, v) in acc.iter_mut().zip([
                        s.color.x,
                        s.color.y,
                        s.color.z,
                        1.0,
                        s.albedo.x,
                        s.albedo.y,
                        s.albedo.z,
                        luma * luma,
                        s.normal.x,
                        s.normal.y,
                        s.normal.z,
                        0.0,
                    ]) {
                        *a += v;
                    }
                }
            });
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

    /// The image so far: linear RGBA (alpha 1), row by row from the top.
    pub fn read_linear(&self) -> Vec<[f32; 4]> {
        linear_from_raw(&self.accum)
    }

    /// The albedo, normal and variance guides so far.
    pub fn read_features(&self) -> Features {
        features_from_raw(&self.accum, self.samples_done())
    }

    /// The image and its guides from one read, owned (for the denoiser).
    pub fn snapshot(&self) -> Snapshot {
        let samples = self.samples_done();
        Snapshot {
            size: self.options.size,
            samples,
            color: linear_from_raw(&self.accum),
            features: features_from_raw(&self.accum, samples),
        }
    }

    /// The image so far as 8-bit sRGB RGBA.
    pub fn read_srgb8(&self) -> Vec<u8> {
        srgb8(&self.read_linear())
    }
}
