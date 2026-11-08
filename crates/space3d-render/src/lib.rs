//! Real-time wgpu renderer, render passes, offscreen export.
//!
//! No UI toolkit here: the renderer draws into a texture that the UI layer displays.

mod camera;
mod cube;
mod globals;
mod viewport;

pub use camera::Camera;
pub use viewport::{COLOR_FORMAT, DEPTH_FORMAT, DISPLAY_FORMAT, ViewportRenderer};
