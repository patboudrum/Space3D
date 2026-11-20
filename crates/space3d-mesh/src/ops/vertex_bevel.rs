//! Vertex bevel: every selected vertex is replaced by a small face.
//!
//! A new point sits on each edge of the vertex, `width` away from it (measured along the edge).
//! Each face that had the vertex as a corner cuts it between the points of its two edges; the
//! cut follows the profile of [`super::profile`]. The ring of points around the vertex is closed
//! by a cap (see [`super::cap`]); at a boundary vertex the ring is open and the cap, if any, is
//! one polygon whose last side lies on the new boundary.

use std::collections::BTreeMap;

use glam::DVec3;

use super::cap::close_ring;
use super::profile::{BevelShape, Rails};
use super::{OpResult, check_amount, check_not_flipped, finish};
use crate::error::MeshError;
use crate::halfedge::{FaceId, HalfEdgeMesh, VertexId};
use crate::problem::{Param, ParamProblem, SelectionProblem};

/// Bevels the given vertices by `width` > 0 along their edges, with `shape.segments` segments
/// following `shape.profile`.
///
/// Existing faces keep their indices; one cap per vertex that has two or more faces is appended
/// and returned in [`OpResult::faces`]. Two selected vertices on the same edge may take at most
/// half of it each. Vertices that touch no face are refused.
pub fn bevel_vertices(
    mesh: &HalfEdgeMesh,
    vertices: &[VertexId],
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
    if vertices.is_empty() {
        return Err(MeshError::InvalidSelection {
            problem: SelectionProblem::NoVertex,
        });
    }
    let mut selected = vec![false; mesh.vertex_count()];
    for v in vertices {
        match selected.get_mut(v.index()) {
            Some(slot) => *slot = true,
            None => {
                return Err(MeshError::InvalidSelection {
                    problem: SelectionProblem::VertexMissing,
                });
            }
        }
    }

    let (mut positions, mut polygons) = mesh.to_polygons();
    let mut rails = Rails::new(shape);
    // The point on the edge from vertex `.0` towards vertex `.1`.
    let mut points: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    let mut point = |positions: &mut Vec<DVec3>, from: VertexId, to: VertexId| {
        if let Some(&id) = points.get(&(from.0, to.0)) {
            return Ok(id);
        }
        let (a, b) = (mesh.position(from), mesh.position(to));
        let reach = if selected[to.index()] { 0.5 } else { 1.0 } * (b - a).length();
        if width >= reach * (1.0 - 1e-9) {
            return Err(MeshError::InvalidParameter {
                param: Param::Width,
                problem: ParamProblem::ExceedsEdge,
            });
        }
        positions.push(a + (b - a).normalize_or_zero() * width);
        let id = positions.len() as u32 - 1;
        points.insert((from.0, to.0), id);
        Ok(id)
    };

    for f in mesh.faces() {
        let mut poly = Vec::new();
        for h in mesh.face_halfedges(f) {
            let v = mesh.origin(h);
            if !selected[v.index()] {
                poly.push(v.0);
                continue;
            }
            let from_before = point(&mut positions, v, mesh.origin(mesh.prev(h)))?;
            let towards = point(&mut positions, v, mesh.target(h))?;
            poly.push(from_before);
            poly.extend(rails.between(&mut positions, v.0, mesh.position(v), from_before, towards));
            poly.push(towards);
        }
        polygons[f.index()] = poly;
    }

    let mut caps = Vec::new();
    for v in (0..mesh.vertex_count()).filter(|&i| selected[i]) {
        let v = VertexId::from_index(v);
        // `vertex_halfedges` turns the other way round: reverse it so that each corner's
        // outgoing edge is the incoming edge of the next one (see `super::cap`).
        let mut corners = mesh.vertex_halfedges(v);
        corners.reverse();
        let open = mesh.valence(v) != corners.len();
        if corners.len() < 2 {
            // A lone corner of one face: the cut-off piece disappears, nothing to close.
            continue;
        }
        let at = mesh.position(v);
        let mut ring = Vec::new();
        for &c in &corners {
            let before = point(&mut positions, v, mesh.origin(mesh.prev(c)))?;
            let after = point(&mut positions, v, mesh.target(c))?;
            ring.push(before);
            ring.extend(rails.between(&mut positions, v.0, at, before, after));
        }
        if open {
            let last = corners[corners.len() - 1];
            ring.push(point(&mut positions, v, mesh.target(last))?);
            caps.push(ring.into_iter().rev().collect());
        } else {
            caps.extend(close_ring(&mut positions, &rails, at, &ring));
        }
    }

    let first_new = polygons.len();
    polygons.extend(caps);
    let result = finish(positions, &polygons)?;
    let original: Vec<FaceId> = mesh.faces().collect();
    check_not_flipped(mesh, &result, &original, Param::Width)?;
    for i in first_new..polygons.len() {
        if result.face_area(FaceId(i as u32)) < 1e-18 {
            return Err(MeshError::InvalidParameter {
                param: Param::Width,
                problem: ParamProblem::CollapsesFace,
            });
        }
    }
    result.validate()?;
    Ok(OpResult {
        mesh: result,
        faces: (first_new..polygons.len())
            .map(|i| FaceId(i as u32))
            .collect(),
    })
}
