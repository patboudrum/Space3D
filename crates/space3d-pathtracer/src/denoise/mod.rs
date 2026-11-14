//! Denoising a path-traced image with the albedo and normal guides of the first hit.
//!
//! Two backends share one entry point, [`Denoiser`]: Intel OIDN, loaded at run time when its
//! library is installed (see `oidn.rs`), and an edge-avoiding à-trous wavelet filter in pure
//! Rust (see `atrous.rs`) that is always there. [`Denoiser::auto`] prefers OIDN and falls back to
//! the filter, so a missing library degrades the quality, never the render.

mod atrous;
mod oidn;

use std::sync::Arc;

use crate::readback::Features;

pub use atrous::ATrousParams;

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
        match lens.into_iter().find(|&l| l != n) {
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
}

/// A denoiser: create once, then [`Self::run`] on as many images as needed.
#[derive(Clone)]
pub struct Denoiser {
    oidn: Option<Arc<oidn::Oidn>>,
    /// Settings of the built-in filter (also used as the fallback).
    pub atrous: ATrousParams,
}

impl Denoiser {
    /// OIDN when its library can be loaded, else the à-trous filter (the reason is logged).
    pub fn auto() -> Self {
        match oidn::Oidn::load() {
            Ok(o) => Self {
                oidn: Some(Arc::new(o)),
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
            atrous: ATrousParams::default(),
        }
    }

    /// OIDN only: an error when its library is missing (no fallback at run time either).
    pub fn oidn() -> Result<Self, DenoiseError> {
        Ok(Self {
            oidn: Some(Arc::new(oidn::Oidn::load()?)),
            atrous: ATrousParams::default(),
        })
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
            match o.run(input) {
                Ok(pixels) => {
                    return Ok(Denoised {
                        pixels,
                        backend: Backend::Oidn,
                    });
                }
                Err(e) => tracing::warn!("{e}; falling back to the built-in filter"),
            }
        }
        Ok(Denoised {
            pixels: atrous::filter(input, &self.atrous),
            backend: Backend::ATrous,
        })
    }
}
