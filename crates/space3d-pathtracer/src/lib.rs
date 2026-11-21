//! BVH, GPU (WGSL) path tracer, CPU fallback, denoising.
//!
//! No UI toolkit here. The application converts its scene into a [`PtScene`] and a
//! [`PtCamera`]; [`PathTracer::begin`] builds the BVH and returns a [`Render`] that draws one
//! sample of one tile per step (short GPU jobs, progressive, cancellable between steps);
//! [`PathTracer::passes`] draws the data passes (depth, normal, emission, ID) instead of the light and
//! [`PathTracer::ambient_occlusion`] the traced occlusion pass. [`CpuRender`] is the same render on
//! the CPU (rayon), for machines whose GPU cannot run the compute tracer.

mod ao;
mod background;
mod base_maps;
mod bodies;
mod bvh;
mod cpu;
mod denoise;
mod emitters;
mod env;
mod fog;
mod instances;
mod lamps;
mod lighttree;
mod material;
mod multiscatter;
mod normals;
mod passes;
mod pipeline;
mod readback;
mod scene;
mod tracer;
mod upload;
mod volumes;

pub use ao::AoOptions;
pub use background::{BackgroundRender, BackgroundState, Engine, Phase, Picture, Publish};
pub use bodies::{MAX_BODIES, PtPlanet, PtStar, STAR_REFERENCE_DISTANCE};
pub use bvh::{Bvh, Hit, Node, Tri, triangles};
pub use cpu::{CpuLimit, CpuRender, limits as cpu_limits};
pub use denoise::{
    ATrousParams, Backend, Cadence, DenoiseError, DenoiseInput, Denoised, Denoiser, DeviceInfo,
    DevicePolicy, Frame, GuideParams, ProgressiveDenoiser,
};
pub use material::{PtEmissionMap, PtHull, PtMaterial};
pub use passes::Passes;
pub use readback::{Features, Snapshot};
pub use scene::{DEFAULT_SMOOTH_ANGLE, MAX_LIGHTS, PtCamera, PtLight, PtObject, PtScene};
pub use space3d_mesh::ImageData;
pub use space3d_spacekit::VolumeShape;
pub use space3d_spacekit::{FogNoise, MAX_NOISE_OCTAVES};
pub use tracer::{PathTracer, Progress, PtError, Render, RenderOptions};
pub use upload::srgb8;
pub use volumes::{MAX_VOLUMES, PtVolume};
