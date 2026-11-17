//! Errors of the graph and of its evaluation.

use crate::graph::NodeId;
use crate::lut::LutError;

/// Why a graph edit or a graph file was refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum GraphError {
    /// The node does not exist.
    #[error("node {0:?} does not exist")]
    NoNode(NodeId),
    /// The node has no such input.
    #[error("node {0:?} has no input {1}")]
    NoInput(NodeId, usize),
    /// An output node has no result to feed anything with.
    #[error("node {0:?} is an output: nothing can be connected from it")]
    FromOutput(NodeId),
    /// The link would make a node depend on itself.
    #[error("connecting node {from:?} to node {to:?} would make a cycle")]
    Cycle {
        /// Node that would feed.
        from: NodeId,
        /// Node that would be fed.
        to: NodeId,
    },
    /// The file is not a graph file.
    #[error("invalid graph file: {0}")]
    Parse(String),
    /// The file was written by an incompatible version.
    #[error("unsupported graph version {0}")]
    Version(u32),
}

/// Why a graph could not be evaluated.
#[derive(Debug, thiserror::Error)]
pub enum CompositeError {
    /// The graph has no output node.
    #[error("the graph has no output node")]
    NoOutput,
    /// The graph reads no source image, so it has no size.
    #[error("the graph reads no source image")]
    NoSource,
    /// A source node names an image that was not supplied.
    #[error("the source image \"{0}\" was not supplied")]
    MissingSource(String),
    /// Two images of the graph do not have the same size.
    #[error("images of {0:?} and {1:?} pixels cannot be combined")]
    SizeMismatch([u32; 2], [u32; 2]),
    /// A supplied image is empty, too big for the GPU, or its pixel count is wrong.
    #[error("the source image \"{0}\" is not a valid {1} x {2} RGBA image")]
    BadImage(String, u32, u32),
    /// A LUT node's file could not be used.
    #[error("LUT \"{path}\": {reason}")]
    Lut {
        /// The path the node holds.
        path: String,
        /// What is wrong with it.
        reason: LutError,
    },
    /// Reading the result back failed.
    #[error("reading the result back from the GPU failed")]
    Readback,
}
