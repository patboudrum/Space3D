//! Face inset.

use super::sectors::sectors;
use super::{
    OpResult, RegionMode, check_amount, check_not_flipped, face_set, finish, offset_corner,
};
use crate::error::MeshError;
use crate::halfedge::{FaceId, HalfEdgeId, HalfEdgeMesh};
use crate::problem::{Param, ParamProblem};

/// Insets `faces` by `thickness` (> 0): the selection shrinks inside its own border and a ring of
/// quads fills the gap. With [`RegionMode::Region`] only the border of each region is inset (inner
/// vertices stay); with [`RegionMode::Individual`] every face is inset on its own. The inner faces
/// keep their indices ([`OpResult::faces`]). Fails if the thickness would collapse or flip a face.
pub fn inset_faces(
    mesh: &HalfEdgeMesh,
    faces: &[FaceId],
    thickness: f64,
    mode: RegionMode,
) -> Result<OpResult, MeshError> {
    check_amount(thickness, Param::Thickness)?;
    if thickness < 0.0 {
        return Err(MeshError::InvalidParameter {
            param: Param::Thickness,
            problem: ParamProblem::NotPositive,
        });
    }
    let selected = face_set(mesh, faces)?;
    let individual = mode == RegionMode::Individual;
    let in_set = |f: FaceId| selected[f.index()];
    let cut = |_: HalfEdgeId| individual;

    let (mut positions, mut polygons) = mesh.to_polygons();
    let mut corner_vertex = vec![u32::MAX; mesh.halfedge_count()];
    for sector in sectors(mesh, &in_set, &cut) {
        let v = mesh.origin(sector.first());
        let new = if sector.closed {
            v.0
        } else {
            let p = offset_corner(mesh, v, sector.first(), sector.last(), thickness)?;
            positions.push(p);
            positions.len() as u32 - 1
        };
        for &h in &sector.corners {
            corner_vertex[h.index()] = new;
        }
    }

    let mut ring = Vec::new();
    for &f in faces {
        let loop_ = mesh.face_halfedges(f);
        for &h in &loop_ {
            let old = mesh.position(mesh.target(h)) - mesh.position(mesh.origin(h));
            let new = positions[corner_vertex[mesh.next(h).index()] as usize]
                - positions[corner_vertex[h.index()] as usize];
            if new.dot(old) <= 1e-9 * old.length_squared() {
                return Err(MeshError::InvalidParameter {
                    param: Param::Thickness,
                    problem: ParamProblem::CollapsesOrFlipsFace,
                });
            }
        }
        polygons[f.index()] = loop_.iter().map(|h| corner_vertex[h.index()]).collect();
        for &h in &loop_ {
            let on_border = individual
                || mesh
                    .twin(h)
                    .is_none_or(|t| !selected[mesh.face_of(t).index()]);
            if on_border {
                let n = mesh.next(h);
                ring.push(vec![
                    mesh.origin(h).0,
                    mesh.origin(n).0,
                    corner_vertex[n.index()],
                    corner_vertex[h.index()],
                ]);
            }
        }
    }
    polygons.extend(ring);
    let result = finish(positions, &polygons)?;
    check_not_flipped(mesh, &result, faces, Param::Thickness)?;
    result.validate()?;
    let mut inner = faces.to_vec();
    inner.sort_unstable();
    Ok(OpResult {
        mesh: result,
        faces: inner,
    })
}
