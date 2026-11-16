//! Denoising a path-traced image with the albedo and normal guides of the first hit.
//!
//! Two backends share one entry point, [`Denoiser`]: Intel OIDN, loaded at run time when its
//! library is installed (see `oidn.rs`), and an edge-avoiding à-trous wavelet filter in pure
//! Rust (see `atrous.rs`) that is always there. [`Denoiser::auto`] prefers OIDN and falls back to
//! the filter, so a missing library degrades the quality, never the render.

mod atrous;
mod guides;
mod oidn;
mod progressive;

use std::sync::Arc;

use crate::readback::Features;

pub use atrous::ATrousParams;
pub use guides::GuideParams;
pub use progressive::{Cadence, Frame, ProgressiveDenoiser};

/// Why an image could not be denoised.
#[derive(Debug, thiserror::Error)]
pub enum DenoiseError {
    /// The colour or a guide does not have `width * height` pixels.
    #[error("the image is {0} x {1} but a buffer holds {2} pixels")]
    Size(u32, u32, usize),
    /// The OIDN library is not installed, or lacks a function this version needs.
    #[error("Intel OIDN is not available: {0}")]
    OidnUnavailable(String),
    /// OIDN reported an error while filtering.
    #[error("Intel OIDN failed: {0}")]
    Oidn(String),
}

/// Which filter produced an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    /// Intel Open Image Denoise (neural network, best quality).
    Oidn,
    /// The built-in à-trous wavelet filter.
    ATrous,
}

/// Which OIDN device runs the filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DevicePolicy {
    /// The first GPU OIDN can drive, else the CPU; a GPU that fails hands over to the CPU.
    #[default]
    Auto,
    /// The CPU only.
    Cpu,
    /// A GPU only: an error (then the built-in filter) when there is none or it fails.
    Gpu,
}

/// A device OIDN can run on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    /// The name the driver gives it (`"CPU"` for the processor).
    pub name: String,
    /// True for a graphics card, false for the processor.
    pub gpu: bool,
}

/// The noisy image and its guides.
#[derive(Debug, Clone, Copy)]
pub struct DenoiseInput<'a> {
    /// Image size in pixels.
    pub size: [u32; 2],
    /// Linear radiance, RGBA, row by row (as [`crate::Render::read_linear`]).
    pub color: &'a [[f32; 4]],
    /// The first hit's albedo and normal ([`crate::Render::read_features`]).
    pub features: &'a Features,
}

impl DenoiseInput<'_> {
    fn check(&self) -> Result<usize, DenoiseError> {
        let n = self.size[0] as usize * self.size[1] as usize;
        let lens = [
            self.color.len(),
            self.features.albedo.len(),
            self.features.normal.len(),
        ];
        let variance = self.features.variance.as_ref().map(Vec::len);
        match lens.into_iter().chain(variance).find(|&l| l != n) {
            Some(bad) => Err(DenoiseError::Size(self.size[0], self.size[1], bad)),
            None => Ok(n),
        }
    }
}

/// A denoised image and the backend that made it.
#[derive(Debug, Clone, PartialEq)]
pub struct Denoised {
    /// Linear RGBA, alpha 1.
    pub pixels: Vec<[f32; 4]>,
    /// The filter that ran (the fallback when OIDN failed).
    pub backend: Backend,
    /// The OIDN device that ran it; `None` for the built-in filter.
    pub device: Option<DeviceInfo>,
}

/// A denoiser: create once, then [`Self::run`] on as many images as needed.
#[derive(Clone)]
pub struct Denoiser {
    oidn: Option<Arc<oidn::Oidn>>,
    /// Which OIDN device to use (ignored by the built-in filter).
    pub device: DevicePolicy,
    /// Clean the albedo and normal guides before the main filter (OIDN's `cleanAux`; for the
    /// built-in filter, [`ATrousParams::guides`]). On by default: the guides are averages of a
    /// few samples.
    pub prefilter: bool,
    /// Settings of the built-in filter (also used as the fallback).
    pub atrous: ATrousParams,
}

impl Denoiser {
    /// OIDN when its library can be loaded, else the à-trous filter (the reason is logged).
    pub fn auto() -> Self {
        match oidn::Oidn::load() {
            Ok(o) => Self {
                oidn: Some(Arc::new(o)),
                device: DevicePolicy::default(),
                prefilter: true,
                atrous: ATrousParams::default(),
            },
            Err(e) => {
                tracing::info!("{e}; denoising with the built-in filter");
                Self::atrous()
            }
        }
    }

    /// The built-in filter only.
    pub fn atrous() -> Self {
        Self {
            oidn: None,
            device: DevicePolicy::default(),
            prefilter: true,
            atrous: ATrousParams::default(),
        }
    }

    /// OIDN only: an error when its library is missing (no fallback at run time either).
    pub fn oidn() -> Result<Self, DenoiseError> {
        Ok(Self {
            oidn: Some(Arc::new(oidn::Oidn::load()?)),
            device: DevicePolicy::default(),
            prefilter: true,
            atrous: ATrousParams::default(),
        })
    }

    /// The same denoiser on another OIDN device policy.
    pub fn with_device(mut self, device: DevicePolicy) -> Self {
        self.device = device;
        self
    }

    /// The same denoiser with the guide prefilter switched on or off.
    pub fn with_prefilter(mut self, prefilter: bool) -> Self {
        self.prefilter = prefilter;
        self
    }

    /// The devices OIDN offers (empty without OIDN), for a choice in the interface.
    pub fn devices(&self) -> Vec<DeviceInfo> {
        self.oidn.as_ref().map(|o| o.devices()).unwrap_or_default()
    }

    /// The backend [`Self::run`] tries first.
    pub fn backend(&self) -> Backend {
        if self.oidn.is_some() {
            Backend::Oidn
        } else {
            Backend::ATrous
        }
    }

    /// Denoises `input`. If OIDN fails on this image, the failure is logged and the built-in
    /// filter runs instead ([`Denoised::backend`] says which one produced the result).
    pub fn run(&self, input: &DenoiseInput) -> Result<Denoised, DenoiseError> {
        input.check()?;
        if let Some(o) = &self.oidn {
            match o.run(input, self.device, self.prefilter) {
                Ok((pixels, device)) => {
                    return Ok(Denoised {
                        pixels,
                        backend: Backend::Oidn,
                        device: Some(device),
                    });
                }
                Err(e) => tracing::warn!("{e}; falling back to the built-in filter"),
            }
        }
        Ok(Denoised {
            pixels: atrous::filter(input, &self.atrous, self.prefilter),
            backend: Backend::ATrous,
            device: None,
        })
    }
}
