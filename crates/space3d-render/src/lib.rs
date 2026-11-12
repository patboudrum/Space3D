//! Real-time wgpu renderer, render passes, offscreen export.
//!
//! No UI toolkit here: the renderer draws into a texture that the UI layer displays.

mod camera;
mod globals;
mod material;
mod mesh;
mod pipelines;
mod viewport;

pub use camera::Camera;
pub use material::MaterialParams;
pub use mesh::{DrawObject, MeshKey};
pub use viewport::{COLOR_FORMAT, DEPTH_FORMAT, DISPLAY_FORMAT, ViewportRenderer};
