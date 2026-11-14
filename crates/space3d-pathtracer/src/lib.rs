//! BVH, GPU (WGSL) path tracer, CPU fallback, denoising.
//!
//! No UI toolkit here. The application converts its scene into a [`PtScene`] and a
//! [`PtCamera`]; [`PathTracer::begin`] builds the BVH and returns a [`Render`] that draws one
//! sample of one tile per step (short GPU jobs, progressive, cancellable between steps).

mod bodies;
mod bvh;
mod denoise;
mod emitters;
mod env;
mod fog;
mod instances;
mod material;
mod multiscatter;
mod normals;
mod pipeline;
mod readback;
mod scene;
mod tracer;
mod upload;

pub use bodies::{MAX_BODIES, PtPlanet, PtStar, STAR_REFERENCE_DISTANCE};
pub use bvh::{Bvh, Hit, Node, Tri, triangles};
pub use denoise::{Backend, DenoiseError, DenoiseInput, Denoised, Denoiser};
pub use material::{PtEmissionMap, PtHull, PtMaterial};
pub use readback::Features;
pub use scene::{DEFAULT_SMOOTH_ANGLE, MAX_LIGHTS, PtCamera, PtLight, PtObject, PtScene};
pub use tracer::{PathTracer, Progress, PtError, Render, RenderOptions};
