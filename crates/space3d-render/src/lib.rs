//! Real-time wgpu renderer, render passes, offscreen export.
//!
//! No UI toolkit here: the renderer draws into a texture that the UI layer displays.

mod ao;
mod aov;
mod base_maps;
mod bloom;
mod camera;
mod casters;
mod cull;
mod dof;
mod flare;
mod fog;
mod globals;
mod gpu_mesh;
mod gpu_timer;
mod halo_light;
mod instance_shadow;
mod instances;
mod lamp_shadow;
mod lights;
mod material;
mod mesh;
mod pass;
mod perf;
mod pipelines;
mod postfx;
mod scene_pass;
mod shadow;
mod shadow_pass;
mod slots;
mod sun_shadow;
mod taa;
mod target;
mod viewport;
mod volumes;
mod window;

pub use camera::Camera;
pub use gpu_timer::GpuTimes;
pub use instances::{Instance, InstanceBatch, InstanceStats, LodLevel};
pub use lights::DrawLight;
pub use material::{EmissionMapParams, HullParams, MaterialParams};
pub use mesh::{DrawObject, MeshKey};
pub use pass::{
    DEPTH_MAX, DEPTH_MIN, DEPTH_NONE, Pass, decode_depth, decode_id, encode_depth, encode_id,
};
pub use perf::FrameStats;
pub use space3d_mesh::{ImageData, MAX_LAYER_SIDE};
pub use viewport::{
    COLOR_FORMAT, DEPTH_FORMAT, DISPLAY_FORMAT, Export, ExportError, ExportOptions, ExportStatus,
    MAX_SAMPLES, MAX_SIDE, PLANET_MESH, ViewportRenderer,
};
pub use volumes::{DrawVolume, MAX_DRAWN as MAX_DRAWN_VOLUMES};
