//! Node-based compositing graph, effects and look presets.
//!
//! A [`Graph`] is plain data (serialisable, validated); a [`Compositor`] evaluates it on the GPU,
//! one compute pass per node, on linear RGBA images.

mod error;
mod gpu;
mod graph;
mod half;
mod kind;
mod readback;

pub use error::{CompositeError, GraphError};
pub use gpu::{Compositor, SourceImage};
pub use graph::{GRAPH_FORMAT_VERSION, Graph, Node, NodeId};
pub use kind::{BlendMode, IMAGE_SOURCE, NodeKind, SOURCE_NAMES, is_pass_source};
pub use readback::Evaluated;
