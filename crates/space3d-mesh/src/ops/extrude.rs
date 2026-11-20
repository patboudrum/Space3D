//! Face extrusion.

use glam::DVec3;

use super::sectors::sectors;
use super::{OpResult, RegionMode, check_amount, face_set, finish};
use crate::error::MeshError;
use crate::halfedge::{FaceId, HalfEdgeId, HalfEdgeMesh};
use crate::problem::{Param, SelectionProblem};

/// Extrudes `faces` by `distance` along their normal (negative = inwards).
///
/// The selected faces are moved and walls are added along the border of the selection. With
/// [`RegionMode::Region`], faces sharing an edge form a region that moves as one along its
/// area-weighted average normal and keeps its inner edges; with [`RegionMode::Individual`] each
/// face moves along its own normal. The moved faces keep their indices ([`OpResult::faces`]).
pub fn extrude_faces(
    mesh: &HalfEdgeMesh,
    faces: &[FaceId],
    distance: f64,
    mode: RegionMode,
) -> Result<OpResult, MeshError> {
    check_amount(distance, Param::Distance)?;
    let selected = face_set(mesh, faces)?;
    let individual = mode == RegionMode::Individual;
    let in_set = |f: FaceId| selected[f.index()];
    let cut = |_: HalfEdgeId| individual;

    let (mut positions, mut polygons) = mesh.to_polygons();
    let mut corner_vertex = vec![u32::MAX; mesh.halfedge_count()];
    let region_normals = region_normals(mesh, &selected, individual)?;
    for sector in sectors(mesh, &in_set, &cut) {
        let normal = region_normals[mesh.face_of(sector.first()).index()];
        let v = mesh.origin(sector.first());
        let new = positions.len() as u32;
        positions.push(mesh.position(v) + normal * distance);
        for &h in &sector.corners {
            corner_vertex[h.index()] = new;
        }
    }

    let mut walls = Vec::new();
    for &f in faces {
        let loop_ = mesh.face_halfedges(f);
        polygons[f.index()] = loop_.iter().map(|h| corner_vertex[h.index()]).collect();
        for &h in &loop_ {
            let on_border = individual
                || mesh
                    .twin(h)
                    .is_none_or(|t| !selected[mesh.face_of(t).index()]);
            if on_border {
                let n = mesh.next(h);
                walls.push(vec![
                    mesh.origin(h).0,
                    mesh.origin(n).0,
                    corner_vertex[n.index()],
                    corner_vertex[h.index()],
                ]);
            }
        }
    }
    polygons.extend(walls);
    let result = finish(positions, &polygons)?;
    result.validate()?;
    let mut moved = faces.to_vec();
    moved.sort_unstable();
    Ok(OpResult {
        mesh: result,
        faces: moved,
    })
}

/// Unit normal each selected face moves along, indexed by face (zero for unselected faces).
fn region_normals(
    mesh: &HalfEdgeMesh,
    selected: &[bool],
    individual: bool,
) -> Result<Vec<DVec3>, MeshError> {
    let mut normals = vec![DVec3::ZERO; mesh.face_count()];
    let mut seen = vec![false; mesh.face_count()];
    for start in mesh.faces().filter(|f| selected[f.index()]) {
        if seen[start.index()] {
            continue;
        }
        let mut region = vec![start];
        seen[start.index()] = true;
        let mut i = 0;
        while i < region.len() && !individual {
            for h in mesh.face_halfedges(region[i]) {
                if let Some(t) = mesh.twin(h) {
                    let g = mesh.face_of(t);
                    if selected[g.index()] && !seen[g.index()] {
                        seen[g.index()] = true;
                        region.push(g);
                    }
                }
            }
            i += 1;
        }
        let normal = region
            .iter()
            .map(|&f| mesh.face_area_vector(f))
            .sum::<DVec3>()
            .normalize_or_zero();
        if normal == DVec3::ZERO {
            return Err(MeshError::InvalidSelection {
                problem: SelectionProblem::NoNormal,
            });
        }
        for f in region {
            normals[f.index()] = normal;
        }
    }
    Ok(normals)
}
