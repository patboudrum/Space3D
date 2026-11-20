//! Why a path-traced render could not start or go on, as the application tells the panel.
//!
//! The tracer's errors keep their English messages (for the log); `strings::render_errors`
//! turns each variant into a sentence in the selected language. The types mirror the
//! tracer's (the interface does not depend on it); what the system says travels as text so the
//! status stays cheap to copy and compare.

use thiserror::Error;

/// Why a picture could not be denoised.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DenoiseFailure {
    /// A buffer does not hold `width * height` pixels.
    #[error("the image is {width} x {height} but a buffer holds {pixels} pixels")]
    Size {
        /// Width of the image, in pixels.
        width: u32,
        /// Height of the image, in pixels.
        height: u32,
        /// Pixels the buffer holds.
        pixels: usize,
    },
    /// Intel OIDN is not installed, or lacks a function this version needs.
    #[error("Intel OIDN is not available: {0}")]
    OidnUnavailable(String),
    /// OIDN reported an error while filtering.
    #[error("Intel OIDN failed: {0}")]
    Oidn(String),
}

/// Why a render could not run.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RenderFailure {
    /// The graphics card cannot run the path tracer and the render was not on the processor.
    #[error("this graphics card cannot run the path tracer (choose the processor)")]
    NeedGpu,
    /// The image has no pixels or is larger than the tracer allows.
    #[error("invalid image size {width} x {height}")]
    Size {
        /// Width asked, in pixels.
        width: u32,
        /// Height asked, in pixels.
        height: u32,
    },
    /// The scene has more triangles than one buffer can hold.
    #[error("the scene is too large for the path tracer ({triangles} triangles)")]
    TooLarge {
        /// Triangles of the scene.
        triangles: usize,
    },
    /// The picture could not be read back from the graphics card.
    #[error("cannot read the image back from the GPU")]
    Readback,
    /// The render thread panicked.
    #[error("the render thread crashed")]
    Crashed,
    /// The render thread could not be started.
    #[error("cannot start the render thread: {0}")]
    WorkerStart(String),
    /// The thread that converts the scene could not be started.
    #[error("cannot start the scene builder: {0}")]
    BuilderStart(String),
    /// The thread that converts the scene ended without a scene.
    #[error("the scene could not be built")]
    BuilderStopped,
    /// The thread that draws the passes ended without an answer.
    #[error("the passes worker stopped")]
    PassesStopped,
    /// The denoiser failed.
    #[error(transparent)]
    Denoise(#[from] DenoiseFailure),
}
