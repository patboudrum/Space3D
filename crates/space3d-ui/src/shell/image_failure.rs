//! Why a picture could not be exported or composited, as the shell is told by the application.
//!
//! The error types keep their English messages (for the log); `strings::image_errors` turns
//! each variant into a sentence in the selected language.

use space3d_compositor::CompositeError;
use space3d_io::ImageIoError;
use thiserror::Error;

/// Why the tiled export of the viewport failed. It mirrors the renderer's own error (the
/// interface does not depend on the renderer); the limits travel with the variants.
#[derive(Debug, Error)]
pub enum TileFailure {
    /// The picture is empty or too large.
    #[error("image size {width}x{height} is not valid (1 to {max} pixels per side)")]
    Size {
        /// Width asked, in pixels.
        width: u32,
        /// Height asked, in pixels.
        height: u32,
        /// The largest side allowed.
        max: u32,
    },
    /// Samples per pixel out of range.
    #[error("{got} samples per pixel is not valid (1 to {max})")]
    Samples {
        /// Samples asked.
        got: u32,
        /// The most allowed.
        max: u32,
    },
    /// The graphics card cannot draw a tile and its margin that small.
    #[error("the GPU's textures are too small for tiles with their margin ({0} pixels)")]
    Limits(u32),
    /// A tile could not be read back from the graphics card.
    #[error("cannot read the tile back from the GPU")]
    Readback,
    /// The file refused the data.
    #[error("cannot write the image: {0}")]
    Write(std::io::Error),
}

/// Why the tracer's passes are not there to be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PassesProblem {
    /// The render runs on the processor, which draws no passes.
    #[error("the passes need a render on the graphics card")]
    NeedGpu,
    /// Drawing them failed.
    #[error("the passes could not be drawn")]
    DrawFailed,
    /// They are still being drawn.
    #[error("the passes are still being drawn")]
    Pending,
}

/// The failure of an image export, a render save or a compositing evaluation.
#[derive(Debug, Error)]
pub enum ImageFailure {
    /// A picture file could not be written.
    #[error(transparent)]
    Picture(#[from] ImageIoError),
    /// The compositing graph could not be evaluated.
    #[error(transparent)]
    Composite(#[from] CompositeError),
    /// The tiled export of the viewport failed.
    #[error(transparent)]
    Tiles(#[from] TileFailure),
    /// The passes are not available.
    #[error(transparent)]
    Passes(#[from] PassesProblem),
    /// There is nothing rendered to composite.
    #[error("there is no render to composite yet")]
    NoRender,
    /// There is nothing rendered to save.
    #[error("there is no picture to save yet")]
    NoPicture,
    /// The compositing thread could not be started.
    #[error("cannot start the compositing thread: {0}")]
    WorkerStart(std::io::Error),
    /// The compositing thread ended without answering.
    #[error("the compositing thread stopped")]
    WorkerStopped,
}
