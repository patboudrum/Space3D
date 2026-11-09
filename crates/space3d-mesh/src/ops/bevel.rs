//! Edge bevel (chamfer, one segment).
//!
//! Each selected edge is replaced by a strip of quads. At every vertex the selected edges cut
//! the fan of faces into sectors; each sector gets its own vertex, pushed inwards so that the
//! strips are `width` wide measured inside the adjacent faces. Where three or more selected
//! edges meet, a cap polygon closes the corner.

use std::collections::BTreeMap;

use glam::DVec3;

use super::sectors::{Sector, sectors};
use super::{OpResult, check_amount, check_not_flipped, finish, offset_corner};
use crate::error::MeshError;
use crate::halfedge::{FaceId, HalfEdgeId, HalfEdgeMesh, VertexId};

/// Bevels the given edges (either half-edge of an edge may be given) by `width` > 0.
///
/// Supported: edges between two faces, ending at vertices where either two or more selected
/// edges meet, or a single selected edge meets a vertex of valence 3 (the corner of a box). Other
/// configurations return [`MeshError::Unsupported`]. Existing faces keep their indices; the new
/// strips and corner caps are appended and returned in [`OpResult::faces`] (strips first).
pub fn bevel_edges(
    mesh: &HalfEdgeMesh,
    edges: &[HalfEdgeId],
    width: f64,
) -> Result<OpResult, MeshError> {
    check_amount(width, "width")?;
    if width < 0.0 {
        return Err(MeshError::InvalidParameter {
            name: "width",
            reason: "must be positive",
        });
    }
    if edges.is_empty() {
        return Err(MeshError::InvalidSelection {
            reason: "no edge selected",
        });
    }
    let mut selected = vec![false; mesh.halfedge_count()];
    let mut selected_at = vec![0usize; mesh.vertex_count()];
    for &h in edges {
        if h.index() >= selected.len() {
            return Err(MeshError::InvalidSelection {
                reason: "edge does not exist",
            });
        }
        let twin = mesh.twin(h).ok_or(MeshError::InvalidSelection {
            reason: "boundary edges cannot be bevelled",
        })?;
        if !selected[h.index()] {
            selected[h.index()] = true;
            selected[twin.index()] = true;
            selected_at[mesh.origin(h).index()] += 1;
            selected_at[mesh.origin(twin).index()] += 1;
        }
    }

    let all = |_: FaceId| true;
    let cut = |h: HalfEdgeId| selected[h.index()];
    let (mut positions, mut polygons) = mesh.to_polygons();
    let mut incoming: Vec<u32> = (0..mesh.halfedge_count() as u32)
        .map(|i| mesh.origin(HalfEdgeId(i)).0)
        .collect();
    let mut outgoing = incoming.clone();
    let mut corner_sector = vec![usize::MAX; mesh.halfedge_count()];
    let mut touched: BTreeMap<VertexId, Vec<usize>> = BTreeMap::new();
    let all_sectors: Vec<Sector> = sectors(mesh, &all, &cut)
        .into_iter()
        .filter(|s| selected_at[mesh.origin(s.first()).index()] > 0)
        .collect();
    let mut sector_vertex = vec![(0u32, 0u32); all_sectors.len()];

    for (i, sector) in all_sectors.iter().enumerate() {
        let v = mesh.origin(sector.first());
        if mesh.valence(v) != mesh.vertex_halfedges(v).len() {
            return Err(MeshError::Unsupported {
                reason: "bevelled edge touches a boundary vertex",
            });
        }
        for &h in &sector.corners {
            corner_sector[h.index()] = i;
        }
        touched.entry(v).or_default().push(i);
    }

    for (v, list) in &touched {
        if list.len() == 1 {
            let sector = &all_sectors[list[0]];
            let (start, end) = single_edge_points(mesh, *v, sector, width)?;
            let mut push = |p: DVec3| {
                positions.push(p);
                positions.len() as u32 - 1
            };
            let (a, b) = (push(start), push(end));
            sector_vertex[list[0]] = (a, b);
            let c = &sector.corners;
            incoming[c[0].index()] = a;
            outgoing[c[0].index()] = a;
            incoming[c[1].index()] = a;
            outgoing[c[1].index()] = b;
            incoming[c[2].index()] = b;
            outgoing[c[2].index()] = b;
        } else {
            for &i in list {
                let sector = &all_sectors[i];
                let p = offset_corner(mesh, *v, sector.first(), sector.last(), width)?;
                positions.push(p);
                let id = positions.len() as u32 - 1;
                sector_vertex[i] = (id, id);
                for &h in &sector.corners {
                    incoming[h.index()] = id;
                    outgoing[h.index()] = id;
                }
            }
        }
    }

    for f in mesh.faces() {
        let mut poly = Vec::new();
        for h in mesh.face_halfedges(f) {
            poly.push(incoming[h.index()]);
            if outgoing[h.index()] != incoming[h.index()] {
                poly.push(outgoing[h.index()]);
            }
        }
        polygons[f.index()] = poly;
    }

    let mut new_faces = Vec::new();
    for raw in 0..mesh.halfedge_count() as u32 {
        let h = HalfEdgeId(raw);
        let Some(twin) = mesh.twin(h) else { continue };
        if !selected[h.index()] || twin < h {
            continue;
        }
        let (nh, nt) = (mesh.next(h), mesh.next(twin));
        new_faces.push(vec![
            incoming[nh.index()],
            outgoing[h.index()],
            incoming[nt.index()],
            outgoing[twin.index()],
        ]);
    }
    for (_, list) in touched.iter().filter(|(_, l)| l.len() >= 3) {
        new_faces.push(cap(
            mesh,
            &all_sectors,
            &corner_sector,
            &sector_vertex,
            list,
        ));
    }
    let first_new = polygons.len();
    polygons.extend(new_faces);

    let result = finish(positions, &polygons)?;
    let original: Vec<FaceId> = mesh.faces().collect();
    check_not_flipped(mesh, &result, &original)?;
    for f in (first_new..polygons.len()).map(|i| FaceId(i as u32)) {
        if result.face_area(f) < 1e-18 {
            return Err(MeshError::InvalidParameter {
                name: "width",
                reason: "too large: a face would collapse",
            });
        }
    }
    result.validate()?;
    let faces = (first_new..polygons.len())
        .map(|i| FaceId(i as u32))
        .collect();
    Ok(OpResult {
        mesh: result,
        faces,
    })
}

/// New points for a vertex where a single selected edge ends (valence 3 only): one on each of the
/// two other edges, `width` away from the bevel measured inside the faces next to it.
fn single_edge_points(
    mesh: &HalfEdgeMesh,
    v: VertexId,
    sector: &Sector,
    width: f64,
) -> Result<(DVec3, DVec3), MeshError> {
    if sector.corners.len() != 3 {
        return Err(MeshError::Unsupported {
            reason: "a lone bevelled edge needs a vertex of valence 3",
        });
    }
    let at = mesh.position(v);
    let (c1, c3) = (sector.first(), sector.last());
    let d1 = (mesh.position(mesh.target(c1)) - at).normalize_or_zero();
    let d3 = (mesh.position(mesh.origin(mesh.prev(c3))) - at).normalize_or_zero();
    let n1 = super::inward_perpendicular(mesh, mesh.prev(c1))?;
    let n3 = super::inward_perpendicular(mesh, c3)?;
    let (s1, s3) = (d1.dot(n1), d3.dot(n3));
    if s1 < 0.05 || s3 < 0.05 {
        return Err(MeshError::Unsupported {
            reason: "bevel meets an edge at a grazing angle",
        });
    }
    Ok((at + d1 * (width / s1), at + d3 * (width / s3)))
}

/// Cap polygon closing a vertex where three or more bevelled edges meet.
fn cap(
    mesh: &HalfEdgeMesh,
    all: &[Sector],
    corner_sector: &[usize],
    sector_vertex: &[(u32, u32)],
    list: &[usize],
) -> Vec<u32> {
    let mut order = vec![list[0]];
    loop {
        let last = all[*order.last().unwrap_or(&list[0])].last();
        let Some(twin) = mesh.twin(last) else { break };
        let next = corner_sector[mesh.next(twin).index()];
        if next == order[0] || order.len() > list.len() {
            break;
        }
        order.push(next);
    }
    order.iter().rev().map(|&i| sector_vertex[i].0).collect()
}
