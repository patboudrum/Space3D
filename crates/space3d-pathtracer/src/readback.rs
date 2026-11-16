//! Reading the accumulation buffer back: the image and the denoiser's guides.
//!
//! Each pixel holds three `vec4` (48 bytes): the radiance sum and sample count, the sum of the
//! first hit's albedo (and, in its spare slot, the sum of the samples' squared luminance), the
//! sum of its shading normal. Dividing by the count gives the means.

use wgpu::{BufferUsages, MapMode};

use crate::tracer::{PtError, Render};
use crate::upload::srgb8;

/// Bytes the accumulation buffer keeps per pixel.
pub(crate) const PIXEL_BYTES: u64 = 48;

/// What the camera ray sees first, per pixel: the guides a denoiser needs next to the colour.
#[derive(Debug, Clone, PartialEq)]
pub struct Features {
    /// Mean reflectance of the first hit, `0..1` (the sky's or a star's colour where there is no
    /// surface; the fog's albedo where the fog scatters first).
    pub albedo: Vec<[f32; 3]>,
    /// Mean shading normal of the first hit in world space (zero where there is no surface; it
    /// is shorter than 1 on silhouettes, where the samples disagree).
    pub normal: Vec<[f32; 3]>,
    /// Variance of the *mean* luminance of each pixel, estimated from its own samples
    /// (`(E[x²] - E[x]²) / (n - 1)`); `None` when it is unknown (fewer than two samples, or an
    /// image that did not come from the tracer). The built-in filter then estimates it from the
    /// neighbours, which counts every edge and gradient as noise.
    pub variance: Option<Vec<f32>>,
}

impl Render {
    /// The raw accumulation buffer: `size.0 * size.1 * 12` floats.
    pub(crate) fn read_raw(&self) -> Result<Vec<f32>, PtError> {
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
        staging.map_async(MapMode::Read, .., move |r| {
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
        Ok(mapped
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect())
    }

    /// The image so far: linear RGBA (alpha 1), row by row from the top; pixels not yet drawn
    /// are black.
    pub fn read_linear(&self) -> Result<Vec<[f32; 4]>, PtError> {
        Ok(linear_from_raw(&self.read_raw()?))
    }

    /// The albedo and normal guides so far, same layout as [`Self::read_linear`].
    pub fn read_features(&self) -> Result<Features, PtError> {
        Ok(features_from_raw(&self.read_raw()?, self.samples_done()))
    }

    /// The image and its guides so far from **one** read of the accumulation buffer, owned so it
    /// can leave for another thread (see [`crate::ProgressiveDenoiser`]).
    pub fn snapshot(&self) -> Result<Snapshot, PtError> {
        let raw = self.read_raw()?;
        let samples = self.samples_done();
        Ok(Snapshot {
            size: self.options.size,
            samples,
            color: linear_from_raw(&raw),
            features: features_from_raw(&raw, samples),
        })
    }

    /// The image so far as 8-bit sRGB RGBA (values above 1 are clipped).
    pub fn read_srgb8(&self) -> Result<Vec<u8>, PtError> {
        Ok(srgb8(&self.read_linear()?))
    }
}

/// The image and guides of a render at one moment, owned ([`Render::snapshot`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    /// Image size in pixels.
    pub size: [u32; 2],
    /// Complete samples per pixel drawn when it was taken.
    pub samples: u32,
    /// Linear RGBA, as [`Render::read_linear`].
    pub color: Vec<[f32; 4]>,
    /// The guides, as [`Render::read_features`].
    pub features: Features,
}

pub(crate) fn linear_from_raw(raw: &[f32]) -> Vec<[f32; 4]> {
    raw.as_chunks::<12>()
        .0
        .iter()
        .map(|p| {
            let n = p[3].max(1.0);
            [p[0] / n, p[1] / n, p[2] / n, 1.0]
        })
        .collect()
}

pub(crate) fn features_from_raw(raw: &[f32], samples: u32) -> Features {
    let mut features = Features {
        albedo: Vec::with_capacity(raw.len() / 12),
        normal: Vec::with_capacity(raw.len() / 12),
        variance: None,
    };
    let mut variance = Vec::with_capacity(raw.len() / 12);
    for p in raw.as_chunks::<12>().0.iter() {
        let n = p[3].max(1.0);
        features.albedo.push([p[4] / n, p[5] / n, p[6] / n]);
        features.normal.push([p[8] / n, p[9] / n, p[10] / n]);
        // Luminance of the mean, then the unbiased variance of that mean.
        let mean = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
        let mean = mean / n;
        variance.push(if n > 1.0 {
            ((p[7] / n - mean * mean) / (n - 1.0)).max(0.0)
        } else {
            0.0
        });
    }
    if samples > 1 {
        features.variance = Some(variance);
    }
    features
}
