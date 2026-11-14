//! Real-time wgpu renderer, render passes, offscreen export.
//!
//! No UI toolkit here: the renderer draws into a texture that the UI layer displays.

mod ao;
mod bloom;
mod camera;
mod cull;
mod dof;
mod flare;
mod fog;
mod globals;
mod gpu_mesh;
mod instance_shadow;
mod instances;
mod lights;
mod material;
mod mesh;
mod pipelines;
mod postfx;
mod scene_pass;
mod shadow;
mod shadow_pass;
mod slots;
mod taa;
mod target;
mod viewport;
mod window;

pub use camera::Camera;
pub use instances::{Instance, InstanceBatch, InstanceStats, LodLevel};
pub use lights::DrawLight;
pub use material::{EmissionMapParams, HullParams, MaterialParams};
pub use mesh::{DrawObject, MeshKey};
pub use viewport::{
    COLOR_FORMAT, DEPTH_FORMAT, DISPLAY_FORMAT, Export, ExportError, ExportOptions, ExportStatus,
    PLANET_MESH, ViewportRenderer,
};
