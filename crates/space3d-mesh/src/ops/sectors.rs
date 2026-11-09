//! Fans ("sectors") of faces around a vertex, the building block of every local operator.
//!
//! A *corner* is a half-edge seen from its origin vertex: it stands for the angle of its face at
//! that vertex. Corners of neighbouring faces around a vertex are chained across the edges that
//! are not *cut*. A maximal chain is a sector: operators give each sector its own new vertex.

use crate::halfedge::{FaceId, HalfEdgeId, HalfEdgeMesh};

/// A maximal fan of corners around one vertex, in rotation order (see [`HalfEdgeMesh::next`]).
#[derive(Debug, Clone)]
pub(crate) struct Sector {
    /// Corners (half-edges whose origin is the vertex), first to last.
    pub corners: Vec<HalfEdgeId>,
    /// `true` when the fan closes on itself: no cut edge and no boundary stops it.
    pub closed: bool,
}

impl Sector {
    /// First corner: its incoming edge is a cut (or a boundary) unless the sector is closed.
    pub fn first(&self) -> HalfEdgeId {
        self.corners[0]
    }

    /// Last corner: its outgoing edge is a cut (or a boundary) unless the sector is closed.
    pub fn last(&self) -> HalfEdgeId {
        self.corners[self.corners.len() - 1]
    }
}

/// Corner reached by crossing the outgoing edge of corner `h`, if that edge is crossable.
fn forward(
    mesh: &HalfEdgeMesh,
    h: HalfEdgeId,
    in_set: &dyn Fn(FaceId) -> bool,
    cut: &dyn Fn(HalfEdgeId) -> bool,
) -> Option<HalfEdgeId> {
    let twin = mesh.twin(h)?;
    (!cut(h) && in_set(mesh.face_of(twin))).then(|| mesh.next(twin))
}

/// Corner reached by crossing the incoming edge of corner `h`, if that edge is crossable.
fn backward(
    mesh: &HalfEdgeMesh,
    h: HalfEdgeId,
    in_set: &dyn Fn(FaceId) -> bool,
    cut: &dyn Fn(HalfEdgeId) -> bool,
) -> Option<HalfEdgeId> {
    let incoming = mesh.prev(h);
    let twin = mesh.twin(incoming)?;
    (!cut(incoming) && in_set(mesh.face_of(twin))).then_some(twin)
}

/// Every sector made of corners of faces in `in_set`. Two corners are chained when their faces
/// share an edge that has two faces, both in the set, and that `cut` (a symmetric predicate on
/// half-edges) does not cut. Deterministic: sectors come in increasing order of first half-edge.
pub(crate) fn sectors(
    mesh: &HalfEdgeMesh,
    in_set: &dyn Fn(FaceId) -> bool,
    cut: &dyn Fn(HalfEdgeId) -> bool,
) -> Vec<Sector> {
    let mut visited = vec![false; mesh.halfedge_count()];
    let mut out = Vec::new();
    for raw in 0..mesh.halfedge_count() as u32 {
        let seed = HalfEdgeId(raw);
        if visited[seed.index()] || !in_set(mesh.face_of(seed)) {
            continue;
        }
        let mut start = seed;
        let mut closed = false;
        while let Some(before) = backward(mesh, start, in_set, cut) {
            if before == seed {
                closed = true;
                break;
            }
            start = before;
        }
        let mut corners = vec![start];
        visited[start.index()] = true;
        let mut cur = start;
        while let Some(after) = forward(mesh, cur, in_set, cut) {
            if after == start {
                break;
            }
            corners.push(after);
            visited[after.index()] = true;
            cur = after;
        }
        out.push(Sector { corners, closed });
    }
    out
}
