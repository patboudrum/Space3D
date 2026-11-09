//! Half-edge mesh, primitives and mesh operators (extrude, inset, bevel, mirror, array, boolean).
//!
//! Headless and deterministic. [`HalfEdgeMesh`] is built from polygons (always manifold, see
//! [`MeshError`]), queried through handles ([`VertexId`], [`HalfEdgeId`], [`FaceId`]) and edited by
//! operators that rebuild it. [`primitives`] provides the base shapes.

mod error;
mod flat;
mod geometry;
mod halfedge;
mod ops;
pub mod primitives;
mod validate;

pub use error::MeshError;
pub use flat::{FlatMesh, RayHit};
pub use halfedge::{FaceId, HalfEdgeId, HalfEdgeMesh, VertexId};
pub use ops::{OpResult, RegionMode, bevel_edges, extrude_faces, inset_faces};
