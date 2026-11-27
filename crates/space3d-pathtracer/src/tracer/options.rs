//! What a render is asked for ([`RenderOptions`]), how a step went ([`Progress`]) and why a
//! render could not start ([`PtError`]).

/// Why a render could not start or go on.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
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
    /// The thread that renders panicked.
    #[error("the render thread crashed")]
    Crashed,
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
