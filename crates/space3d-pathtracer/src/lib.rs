//! BVH, GPU (WGSL) path tracer, CPU fallback, denoising.
//!
//! No UI toolkit here. The application converts its scene into a [`PtScene`] and a
//! [`PtCamera`]; [`PathTracer::begin`] builds the BVH and returns a [`Render`] that draws one
//! sample of one tile per step (short GPU jobs, progressive, cancellable between steps).

mod bvh;
mod emitters;
mod env;
mod fog;
mod multiscatter;
mod pipeline;
mod scene;
mod tracer;
mod upload;

pub use bvh::{Bvh, Hit, Node, Tri, triangles};
pub use scene::{MAX_LIGHTS, PtCamera, PtLight, PtMaterial, PtObject, PtScene};
pub use tracer::{PathTracer, Progress, PtError, Render, RenderOptions};
