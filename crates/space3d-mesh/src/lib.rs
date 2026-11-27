//! Half-edge mesh, primitives and mesh operators (extrude, inset, bevel, boolean) and non-destructive modifiers (mirror, array).
//!
//! Headless and deterministic. [`HalfEdgeMesh`] is built from polygons (always manifold, see
//! [`MeshError`]), queried through handles ([`VertexId`], [`HalfEdgeId`], [`FaceId`]) and edited by
//! operators that rebuild it. [`primitives`] provides the base shapes.

mod corner_normal;
mod corner_uv;
mod error;
mod flat;
mod geometry;
mod halfedge;
mod image_layers;
mod lod;
mod modifiers;
mod ops;
pub mod primitives;
mod problem;
mod repair;
mod uv;
mod validate;

pub use error::{BooleanError, MeshError};
pub use flat::{FlatMesh, RayHit};
pub use halfedge::{FaceId, HalfEdgeId, HalfEdgeMesh, VertexId};
pub use image_layers::{ImageData, MAX_LAYER_SIDE, layer_side, resample};
pub use modifiers::{
    ArrayParams, Axis, BooleanParams, ClipSide, Evaluation, MAX_ARRAY_ANGLE, MAX_ARRAY_COUNT,
    MAX_MODIFIED_FACES, MirrorParams, ModifiedMesh, Modifier, ModifierKind, NO_SOURCE_FACE,
    PlaneLink, Tool, evaluate, evaluate_controlled, evaluate_with,
};
pub use ops::{
    BevelShape, BooleanControl, BooleanOp, MAX_BEVEL_SEGMENTS, MAX_BOOLEAN_TRIANGLES, OpResult,
    RegionMode, bevel_edges, bevel_edges_shaped, bevel_vertices, boolean, boolean_with_control,
    extrude_faces, inset_faces, region_border,
};
pub use problem::{Param, ParamProblem, SelectionProblem, UnsupportedCase};
pub use repair::{Repaired, repair_polygons};
pub use uv::triplanar_uv;
