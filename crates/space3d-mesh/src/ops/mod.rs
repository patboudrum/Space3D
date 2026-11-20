//! Mesh operators: extrude, inset, bevel and booleans.
//!
//! Operators never edit a mesh in place (ADR-0009): they read its polygons, build a new polygon
//! soup and rebuild a validated [`HalfEdgeMesh`]. Face indices are stable where possible: a face
//! that is replaced keeps its index, new faces are appended, so [`OpResult::faces`] can be used
//! directly as the next selection. See ADR-0011.

mod bevel;
mod boolean;
mod boolean_control;
mod cap;
mod extrude;
mod inset;
mod merge;
mod profile;
mod sectors;
mod vertex_bevel;

use glam::DVec3;

pub use bevel::{bevel_edges, bevel_edges_shaped};
pub use boolean::{BooleanOp, MAX_BOOLEAN_TRIANGLES, boolean, boolean_with_control};
pub use boolean_control::BooleanControl;
pub use extrude::extrude_faces;
pub use inset::inset_faces;
pub use profile::{BevelShape, MAX_BEVEL_SEGMENTS};
pub use vertex_bevel::bevel_vertices;

use crate::error::MeshError;
use crate::halfedge::{FaceId, HalfEdgeId, HalfEdgeMesh, VertexId};
use crate::problem::{Param, ParamProblem, SelectionProblem, UnsupportedCase};

/// How a face selection is grouped by [`extrude_faces`] and [`inset_faces`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RegionMode {
    /// Faces sharing an edge move together as one region (inner edges are kept).
    Region,
    /// Every face is processed on its own.
    Individual,
}

/// A new mesh plus the faces an editor should select next.
#[derive(Debug, Clone, PartialEq)]
pub struct OpResult {
    /// The edited mesh (validated).
    pub mesh: HalfEdgeMesh,
    /// Faces to select after the operation (the moved / inner faces, or the bevel strips).
    pub faces: Vec<FaceId>,
}

/// Faces of a selection as a membership table, rejecting empty, out-of-range or repeated input.
fn face_set(mesh: &HalfEdgeMesh, faces: &[FaceId]) -> Result<Vec<bool>, MeshError> {
    if faces.is_empty() {
        return Err(MeshError::InvalidSelection {
            problem: SelectionProblem::NoFace,
        });
    }
    let mut set = vec![false; mesh.face_count()];
    for f in faces {
        match set.get_mut(f.index()) {
            None => {
                return Err(MeshError::InvalidSelection {
                    problem: SelectionProblem::FaceMissing,
                });
            }
            Some(slot) if *slot => {
                return Err(MeshError::InvalidSelection {
                    problem: SelectionProblem::FaceTwice,
                });
            }
            Some(slot) => *slot = true,
        }
    }
    Ok(set)
}

/// Half-edges around the outside of a face selection: those of a selected face whose neighbour
/// across the edge is not selected (or does not exist). Edges between two selected faces are not
/// listed, so a region is bevelled along its outline only. Out-of-range faces are ignored.
pub fn region_border(mesh: &HalfEdgeMesh, faces: &[FaceId]) -> Vec<HalfEdgeId> {
    let mut selected = vec![false; mesh.face_count()];
    for f in faces {
        if let Some(slot) = selected.get_mut(f.index()) {
            *slot = true;
        }
    }
    let mut out = Vec::new();
    for f in mesh.faces().filter(|f| selected[f.index()]) {
        for h in mesh.face_halfedges(f) {
            if mesh
                .twin(h)
                .is_none_or(|t| !selected[mesh.face_of(t).index()])
            {
                out.push(h);
            }
        }
    }
    out
}

fn check_amount(value: f64, param: Param) -> Result<(), MeshError> {
    if !value.is_finite() {
        return Err(MeshError::InvalidParameter {
            param,
            problem: ParamProblem::NotFinite,
        });
    }
    if value.abs() < 1e-9 {
        return Err(MeshError::InvalidParameter {
            param,
            problem: ParamProblem::Zero,
        });
    }
    Ok(())
}

/// Unit vector, in the plane of the face of corner `h`, perpendicular to the edge `edge` of that
/// face and pointing into the face.
fn inward_perpendicular(mesh: &HalfEdgeMesh, edge: HalfEdgeId) -> Result<DVec3, MeshError> {
    let normal = mesh.face_normal(mesh.face_of(edge));
    let dir =
        (mesh.position(mesh.target(edge)) - mesh.position(mesh.origin(edge))).normalize_or_zero();
    let perp = normal.cross(dir).normalize_or_zero();
    if perp == DVec3::ZERO {
        return Err(MeshError::Unsupported {
            case: UnsupportedCase::DegenerateFace,
        });
    }
    Ok(perp)
}

/// Point reached from `v` where the lines parallel to the sector's two bounding edges, offset by
/// `amount` into their faces, meet. `start` is the first corner of the sector (its incoming edge
/// bounds it), `end` the last (its outgoing edge bounds it).
fn offset_corner(
    mesh: &HalfEdgeMesh,
    v: VertexId,
    start: HalfEdgeId,
    end: HalfEdgeId,
    amount: f64,
) -> Result<DVec3, MeshError> {
    let left = inward_perpendicular(mesh, mesh.prev(start))?;
    let right = inward_perpendicular(mesh, end)?;
    let denom = 1.0 + left.dot(right);
    if denom < 1e-6 {
        return Err(MeshError::Unsupported {
            case: UnsupportedCase::EdgesFoldBack,
        });
    }
    Ok(mesh.position(v) + (left + right) * (amount / denom))
}

/// Rebuilds the mesh after dropping vertices no face uses. Callers check the geometry of the
/// result, then call [`HalfEdgeMesh::validate`].
pub(crate) fn finish(positions: Vec<DVec3>, faces: &[Vec<u32>]) -> Result<HalfEdgeMesh, MeshError> {
    let mut remap = vec![u32::MAX; positions.len()];
    for &v in faces.iter().flatten() {
        remap[v as usize] = 0;
    }
    let mut kept = Vec::new();
    for (old, slot) in remap.iter_mut().enumerate() {
        if *slot == 0 {
            *slot = kept.len() as u32;
            kept.push(positions[old]);
        }
    }
    let faces: Vec<Vec<u32>> = faces
        .iter()
        .map(|f| f.iter().map(|&v| remap[v as usize]).collect())
        .collect();
    HalfEdgeMesh::from_polygons(&kept, &faces)
}

/// Rejects a result whose selected faces were flipped or collapsed by an excessive amount.
fn check_not_flipped(
    before: &HalfEdgeMesh,
    after: &HalfEdgeMesh,
    faces: &[FaceId],
    param: Param,
) -> Result<(), MeshError> {
    for &f in faces {
        let old = before.face_area_vector(f);
        let new = after.face_area_vector(f);
        if new.dot(old) <= 1e-12 * old.length_squared().max(1e-300) {
            return Err(MeshError::InvalidParameter {
                param,
                problem: ParamProblem::CollapsesOrFlipsFace,
            });
        }
    }
    Ok(())
}
