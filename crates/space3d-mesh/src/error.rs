//! Error type shared by mesh construction, validation and primitives.

use crate::problem::{Param, ParamProblem, SelectionProblem, UnsupportedCase};
use thiserror::Error;

/// Why a mesh (or a primitive's parameters) was rejected.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MeshError {
    /// A face references a vertex index that does not exist.
    #[error("face {face} references vertex {vertex} but the mesh has only {count} vertices")]
    VertexOutOfRange {
        /// Face index.
        face: usize,
        /// Offending vertex index.
        vertex: u32,
        /// Number of vertices in the mesh.
        count: usize,
    },
    /// A face has fewer than three vertices.
    #[error("face {face} has {len} vertices (at least 3 are required)")]
    FaceTooSmall {
        /// Face index.
        face: usize,
        /// Number of vertices given.
        len: usize,
    },
    /// A face lists the same vertex twice.
    #[error("face {face} uses vertex {vertex} more than once")]
    RepeatedVertex {
        /// Face index.
        face: usize,
        /// Repeated vertex index.
        vertex: u32,
    },
    /// Two faces use the same directed edge: non-manifold edge or inconsistent orientation.
    #[error(
        "directed edge {from}->{to} is used by more than one face (non-manifold edge or \
         inconsistent orientation, seen again in face {face})"
    )]
    DuplicateEdge {
        /// Edge start vertex.
        from: u32,
        /// Edge end vertex.
        to: u32,
        /// Face that repeats the edge.
        face: usize,
    },
    /// The faces around a vertex do not form a single fan (bow-tie vertex).
    #[error("vertex {vertex} is pinched: its faces do not form a single fan")]
    PinchedVertex {
        /// Vertex index.
        vertex: u32,
    },
    /// A vertex belongs to no face.
    #[error("vertex {vertex} is not used by any face")]
    UnusedVertex {
        /// Vertex index.
        vertex: u32,
    },
    /// A position contains NaN or an infinity.
    #[error("vertex {vertex} has a non-finite position")]
    NonFinitePosition {
        /// Vertex index.
        vertex: u32,
    },
    /// The operation was stopped on request (see `BooleanControl`); nothing was built.
    #[error("the operation was cancelled")]
    Cancelled,
    /// The mesh has more elements than 32-bit indices can address.
    #[error("mesh too large for 32-bit indices")]
    TooLarge,
    /// A parameter of a primitive, an operator or a modifier is out of its valid range.
    #[error("invalid parameter `{param}`: {problem}")]
    InvalidParameter {
        /// The parameter.
        param: Param,
        /// What is wrong with it.
        problem: ParamProblem,
    },
    /// The selection given to an operator cannot be used.
    #[error("invalid selection: {problem}")]
    InvalidSelection {
        /// Why it was rejected.
        problem: SelectionProblem,
    },
    /// The geometry is valid but the operator does not handle this configuration.
    #[error("unsupported configuration: {case}")]
    Unsupported {
        /// What is not supported.
        case: UnsupportedCase,
    },
    /// A boolean could not be computed; the reason is a variant, so an interface can translate it.
    #[error(transparent)]
    Boolean(#[from] BooleanError),
    /// An internal invariant is broken (found by [`crate::HalfEdgeMesh::validate`]).
    #[error("corrupt mesh: {0}")]
    Corrupt(String),
}

/// Why a boolean could not be computed (the messages are English, for the log; an interface
/// matches on the variant to show its own text).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BooleanError {
    /// One of the two meshes has an open border (or no face).
    #[error("booleans need two closed meshes (no open border)")]
    OpenMesh,
    /// The second mesh was moved by a transform that is not finite or not invertible.
    #[error("the second object has a transform that is not finite or not invertible")]
    BadTransform,
    /// The second object cannot be found, is not a mesh, or is the object itself.
    #[error("the second object is missing, is not a mesh or is the object itself")]
    MissingTool,
    /// Nothing is left (`a - a`, two objects that do not touch for an intersection).
    #[error("the result of the boolean is empty")]
    EmptyResult,
    /// The engine failed or refused the geometry (`detail` is for the log).
    #[error("the boolean engine failed: {0}")]
    Engine(String),
}
