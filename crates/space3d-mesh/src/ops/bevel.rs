//! Edge bevel: a chamfer, or several segments following a rounded profile.
//!
//! Each selected edge is replaced by a strip of quads. At every vertex the selected edges cut
//! the fan of faces into sectors; each sector gets its own vertex, pushed inwards so that the
//! strips are `width` wide measured inside the adjacent faces. Where three or more selected
//! edges meet, a cap closes the corner. With several segments each strip is cut into `segments`
//! rows whose points follow the profile of [`super::profile`].

use std::collections::BTreeMap;

use glam::DVec3;

use super::cap::close_ring;
use super::profile::{BevelShape, Rails};
use super::sectors::{Sector, sectors};
use super::{OpResult, check_amount, check_not_flipped, finish, offset_corner};
use crate::error::MeshError;
use crate::halfedge::{FaceId, HalfEdgeId, HalfEdgeMesh, VertexId};
use crate::problem::{Param, ParamProblem, SelectionProblem, UnsupportedCase};

/// Bevels the given edges (either half-edge of an edge may be given) by `width` > 0.
///
/// A flat chamfer: [`bevel_edges_shaped`] with one segment.
pub fn bevel_edges(
    mesh: &HalfEdgeMesh,
    edges: &[HalfEdgeId],
    width: f64,
) -> Result<OpResult, MeshError> {
    bevel_edges_shaped(mesh, edges, width, BevelShape::default())
}

/// Bevels the given edges (either half-edge of an edge may be given) by `width` > 0, cut in
/// `shape.segments` strips following `shape.profile`.
///
/// Supported: edges between two faces, ending at vertices where either two or more selected
/// edges meet, a single selected edge meets a vertex of any valence ≥ 3, or the vertex lies on a
/// boundary (the strip then ends on the boundary edges, no corner to close). Other configurations
/// (grazing angles, degenerate faces) return [`MeshError::Unsupported`]. Existing faces keep their indices; the
/// new strips, fills and corner caps are appended and returned in [`OpResult::faces`] (strips
/// first).
pub fn bevel_edges_shaped(
    mesh: &HalfEdgeMesh,
    edges: &[HalfEdgeId],
    width: f64,
    shape: BevelShape,
) -> Result<OpResult, MeshError> {
    check_amount(width, Param::Width)?;
    shape.check()?;
    if width < 0.0 {
        return Err(MeshError::InvalidParameter {
            param: Param::Width,
            problem: ParamProblem::NotPositive,
        });
    }
    if edges.is_empty() {
        return Err(MeshError::InvalidSelection {
            problem: SelectionProblem::NoEdge,
        });
    }
    let mut selected = vec![false; mesh.halfedge_count()];
    let mut selected_at = vec![0usize; mesh.vertex_count()];
    for &h in edges {
        if h.index() >= selected.len() {
            return Err(MeshError::InvalidSelection {
                problem: SelectionProblem::EdgeMissing,
            });
        }
        let twin = mesh.twin(h).ok_or(MeshError::InvalidSelection {
            problem: SelectionProblem::BoundaryEdge,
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
        for &h in &sector.corners {
            corner_sector[h.index()] = i;
        }
        touched.entry(v).or_default().push(i);
    }

    let mut rails = Rails::new(shape);
    // Extra points a face gets between the two new vertices that replace one of its corners, and
    // the polygons that fill the gap a lone bevel leaves at a vertex of valence > 3.
    let mut corner_extra: BTreeMap<usize, Vec<u32>> = BTreeMap::new();
    let mut fills = Vec::new();
    for (v, list) in &touched {
        let at = mesh.position(*v);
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
            let last = c.len() - 1;
            let between = rails.between(&mut positions, v.0, at, a, b);
            incoming[c[0].index()] = a;
            outgoing[c[0].index()] = a;
            incoming[c[last].index()] = b;
            outgoing[c[last].index()] = b;
            for i in 1..last {
                incoming[c[i].index()] = if i == 1 { a } else { v.0 };
                outgoing[c[i].index()] = if i == last - 1 { b } else { v.0 };
            }
            if last == 2 {
                corner_extra.insert(c[1].index(), between);
            } else {
                // The original vertex stays; the three-sided gap between the new points and it
                // is closed by a polygon (the rail of the profile included).
                let mut fill = vec![v.0, a];
                fill.extend(between);
                fill.push(b);
                fills.push(fill);
            }
        } else {
            for &i in list {
                let sector = &all_sectors[i];
                let p = sector_point(mesh, *v, sector, width)?;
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
            if let Some(extra) = corner_extra.get(&h.index()) {
                poly.extend(extra);
            }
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
        let (w, u) = (mesh.origin(nh), mesh.origin(h));
        let mut rail = |v: VertexId, from: u32, to: u32| {
            let mut points = vec![from];
            points.extend(rails.between(&mut positions, v.0, mesh.position(v), from, to));
            points.push(to);
            points
        };
        let at_w = rail(w, incoming[nh.index()], outgoing[twin.index()]);
        let at_u = rail(u, outgoing[h.index()], incoming[nt.index()]);
        for k in 0..at_w.len() - 1 {
            new_faces.push(vec![at_w[k], at_u[k], at_u[k + 1], at_w[k + 1]]);
        }
    }
    new_faces.extend(fills);
    // A boundary vertex has no corner to close: its strips just end on the boundary.
    for (v, list) in touched
        .iter()
        .filter(|(v, l)| l.len() >= 3 && !is_open(mesh, **v))
    {
        let ring = cap(
            mesh,
            &all_sectors,
            &corner_sector,
            &sector_vertex,
            list,
            &mut |a, b| rails.between(&mut positions, v.0, mesh.position(*v), a, b),
        );
        new_faces.extend(close_ring(&mut positions, &rails, mesh.position(*v), &ring));
    }
    let first_new = polygons.len();
    polygons.extend(new_faces);

    let result = finish(positions, &polygons)?;
    let original: Vec<FaceId> = mesh.faces().collect();
    check_not_flipped(mesh, &result, &original, Param::Width)?;
    for f in (first_new..polygons.len()).map(|i| FaceId(i as u32)) {
        if result.face_area(f) < 1e-18 {
            return Err(MeshError::InvalidParameter {
                param: Param::Width,
                problem: ParamProblem::CollapsesFace,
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

/// Whether `v` lies on a boundary of the mesh.
fn is_open(mesh: &HalfEdgeMesh, v: VertexId) -> bool {
    mesh.valence(v) != mesh.vertex_halfedges(v).len()
}

/// New vertex of a sector. Between two bevelled edges: where the lines `width` inside the faces
/// meet. At a boundary the sector ends on a boundary edge, which the vertex slides along until
/// it is `width` away from the bevelled edge at the other end.
fn sector_point(
    mesh: &HalfEdgeMesh,
    v: VertexId,
    sector: &Sector,
    width: f64,
) -> Result<DVec3, MeshError> {
    let (first, last) = (sector.first(), sector.last());
    let at = mesh.position(v);
    let slide = |dir: DVec3, across: DVec3| {
        let s = dir.dot(across);
        if s < 0.05 {
            return Err(MeshError::Unsupported {
                case: UnsupportedCase::BevelGrazesBoundary,
            });
        }
        Ok(at + dir * (width / s))
    };
    match (
        mesh.twin(mesh.prev(first)).is_none(),
        mesh.twin(last).is_none(),
    ) {
        (false, false) => offset_corner(mesh, v, first, last, width),
        (true, false) => {
            let dir = (mesh.position(mesh.origin(mesh.prev(first))) - at).normalize_or_zero();
            slide(dir, super::inward_perpendicular(mesh, last)?)
        }
        (false, true) => {
            let dir = (mesh.position(mesh.target(last)) - at).normalize_or_zero();
            slide(dir, super::inward_perpendicular(mesh, mesh.prev(first))?)
        }
        (true, true) => Err(MeshError::Unsupported {
            case: UnsupportedCase::BevelMissesBoundaryVertex,
        }),
    }
}

/// New points for a vertex where a single selected edge ends: one on each of the two edges next
/// to it, `width` away from the bevel measured inside the faces next to it.
fn single_edge_points(
    mesh: &HalfEdgeMesh,
    v: VertexId,
    sector: &Sector,
    width: f64,
) -> Result<(DVec3, DVec3), MeshError> {
    if sector.corners.len() < 3 {
        return Err(MeshError::Unsupported {
            case: UnsupportedCase::BevelLoneEdgeValence,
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
            case: UnsupportedCase::BevelGrazesEdge,
        });
    }
    Ok((at + d1 * (width / s1), at + d3 * (width / s3)))
}

/// Ring of vertices closing a vertex where three or more bevelled edges meet, in the winding of
/// the faces: the corner of each sector and the profile points between neighbouring sectors
/// (`between(a, b)` lists them from `a` to `b`).
fn cap(
    mesh: &HalfEdgeMesh,
    all: &[Sector],
    corner_sector: &[usize],
    sector_vertex: &[(u32, u32)],
    list: &[usize],
    between: &mut dyn FnMut(u32, u32) -> Vec<u32>,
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
    let mut ring = Vec::new();
    for (k, &i) in order.iter().enumerate() {
        let (a, b) = (
            sector_vertex[i].0,
            sector_vertex[order[(k + 1) % order.len()]].0,
        );
        ring.push(a);
        ring.extend(between(a, b));
    }
    ring
}
