//! Node-based compositing graph, effects and look presets.
//!
//! A [`Graph`] is plain data (serialisable, validated); a [`Compositor`] evaluates it on the GPU,
//! one compute pass per node, on linear RGBA images.

mod curve;
mod error;
mod gpu;
mod gradient;
mod graph;
mod half;
mod kind;
mod looks;
mod lut;
mod mask;
mod mask_pipeline;
mod paint;
mod readback;
mod run;

pub use curve::{CURVE_SAMPLES, Curve, MIN_POINT_GAP};
pub use error::{CompositeError, GraphError};
pub use gpu::{Compositor, SourceImage};
pub use gradient::{GradientShape, MAX_GRADIENT_LENGTH, MIN_GRADIENT_LENGTH};
pub use graph::{GRAPH_FORMAT_VERSION, Graph, Node, NodeId};
pub use kind::{
    GlareMode, IMAGE_SOURCE, MAX_DOF_RADIUS, MAX_GLARE_DIRECTIONS, MAX_SHARPEN_RADIUS, NodeKind,
    SOURCE_NAMES, is_pass_source,
};
pub use looks::Look;
pub use lut::{Lut3d, LutError, MAX_LUT_FILE_BYTES, MAX_LUT_SIZE, MIN_LUT_SIZE};
pub use mask::{BlendMode, MAX_MASK_SOFTNESS, decode_id, encode_id};
pub use paint::{MAX_PAINT_FLATNESS, MAX_PAINT_RADIUS};
pub use readback::Evaluated;
