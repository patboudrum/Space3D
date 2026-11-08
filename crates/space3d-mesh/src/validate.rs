//! Structural validation and topological invariants of a [`HalfEdgeMesh`].

use crate::error::MeshError;
use crate::halfedge::{FaceId, HalfEdgeId, HalfEdgeMesh, VertexId};

/// Faces whose area vector is shorter than this are reported as degenerate.
const MIN_FACE_AREA: f64 = 1e-12;

fn corrupt(message: impl Into<String>) -> Result<(), MeshError> {
    Err(MeshError::Corrupt(message.into()))
}

impl HalfEdgeMesh {
    /// Checks every internal invariant: index ranges, `next`/`prev` and `twin` symmetry, closed
    /// face loops, one fan per vertex, finite positions, non-degenerate faces.
    ///
    /// Meshes from [`HalfEdgeMesh::from_polygons`] already satisfy the structural part; this is
    /// the safety net for operators and tests (zero-area faces are only caught here).
    pub fn validate(&self) -> Result<(), MeshError> {
        let (nv, nh, nf) = (
            self.positions.len(),
            self.halfedges.len(),
            self.face_halfedge.len(),
        );
        if self.vertex_halfedge.len() != nv {
            return corrupt("vertex_halfedge length differs from vertex count");
        }
        for (i, p) in self.positions.iter().enumerate() {
            if !p.is_finite() {
                return Err(MeshError::NonFinitePosition { vertex: i as u32 });
            }
        }
        for (i, h) in self.halfedges.iter().enumerate() {
            let in_range = h.origin.index() < nv
                && h.next.index() < nh
                && h.prev.index() < nh
                && h.face.index() < nf
                && h.twin.is_none_or(|t| t.index() < nh);
            if !in_range {
                return corrupt(format!("half-edge {i} has an index out of range"));
            }
        }
        if self.face_halfedge.iter().any(|h| h.index() >= nh) {
            return corrupt("face_halfedge index out of range");
        }
        if self.vertex_halfedge.iter().any(|h| h.index() >= nh) {
            return corrupt("vertex_halfedge index out of range");
        }

        for (i, h) in self.halfedges.iter().enumerate() {
            let id = HalfEdgeId(i as u32);
            if self.halfedges[h.next.index()].prev != id
                || self.halfedges[h.prev.index()].next != id
            {
                return corrupt(format!("next/prev mismatch at half-edge {i}"));
            }
            if self.halfedges[h.next.index()].face != h.face {
                return corrupt(format!(
                    "half-edge {i} and its next belong to different faces"
                ));
            }
            if let Some(t) = h.twin {
                let twin = &self.halfedges[t.index()];
                let ok = twin.twin == Some(id)
                    && twin.origin == self.halfedges[h.next.index()].origin
                    && self.halfedges[twin.next.index()].origin == h.origin;
                if !ok {
                    return corrupt(format!("twin mismatch at half-edge {i}"));
                }
            }
        }

        let mut covered = 0;
        for f in self.faces() {
            let start = self.face_halfedge[f.index()];
            if self.halfedges[start.index()].face != f {
                return corrupt(format!("face {} points to a foreign half-edge", f.index()));
            }
            let mut len = 0;
            let mut cur = start;
            loop {
                len += 1;
                cur = self.halfedges[cur.index()].next;
                if cur == start {
                    break;
                }
                if len > nh || self.halfedges[cur.index()].face != f {
                    return corrupt(format!("face {} loop is not closed", f.index()));
                }
            }
            if len < 3 {
                return corrupt(format!("face {} has fewer than 3 half-edges", f.index()));
            }
            covered += len;
            if self.face_area(f) < MIN_FACE_AREA {
                return corrupt(format!("face {} is degenerate (zero area)", f.index()));
            }
        }
        if covered != nh {
            return corrupt("some half-edges belong to no face loop");
        }

        let mut outgoing = vec![0usize; nv];
        for h in &self.halfedges {
            outgoing[h.origin.index()] += 1;
        }
        for v in self.vertices() {
            if self.origin(self.vertex_halfedge[v.index()]) != v {
                return corrupt(format!(
                    "vertex {} points to a foreign half-edge",
                    v.index()
                ));
            }
            if self.vertex_halfedges(v).len() != outgoing[v.index()] {
                return Err(MeshError::PinchedVertex { vertex: v.0 });
            }
        }
        Ok(())
    }

    /// `V - E + F`: 2 for a sphere, 0 for a torus, 1 for a disc.
    pub fn euler_characteristic(&self) -> i64 {
        self.vertex_count() as i64 - self.edge_count() as i64 + self.face_count() as i64
    }

    /// Number of connected pieces (faces linked through shared edges).
    pub fn component_count(&self) -> usize {
        let mut seen = vec![false; self.face_count()];
        let mut components = 0;
        for f in self.faces() {
            if seen[f.index()] {
                continue;
            }
            components += 1;
            seen[f.index()] = true;
            let mut stack = vec![f];
            while let Some(cur) = stack.pop() {
                for h in self.face_halfedges(cur) {
                    if let Some(t) = self.twin(h) {
                        let other: FaceId = self.face_of(t);
                        if !seen[other.index()] {
                            seen[other.index()] = true;
                            stack.push(other);
                        }
                    }
                }
            }
        }
        components
    }

    /// Genus of a closed, connected mesh (0 sphere, 1 torus); `None` otherwise.
    pub fn genus(&self) -> Option<i64> {
        if !self.is_closed() || self.component_count() != 1 {
            return None;
        }
        Some((2 - self.euler_characteristic()) / 2)
    }

    /// Whether a vertex lies on the mesh boundary.
    pub fn is_boundary_vertex(&self, v: VertexId) -> bool {
        // An open fan starts at the half-edge that has no twin.
        self.twin(self.vertex_halfedges(v)[0]).is_none()
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::*;

    fn tetra() -> HalfEdgeMesh {
        let p = [
            DVec3::new(0.0, 0.0, 0.0),
            DVec3::new(1.0, 0.0, 0.0),
            DVec3::new(0.0, 0.0, -1.0),
            DVec3::new(0.0, 1.0, 0.0),
        ];
        HalfEdgeMesh::from_polygons(&p, &[[0, 1, 3], [1, 2, 3], [2, 0, 3], [0, 2, 1]]).unwrap()
    }

    #[test]
    fn valid_mesh_passes_and_has_expected_topology() {
        let m = tetra();
        m.validate().unwrap();
        assert!(m.is_closed());
        assert_eq!(
            (m.vertex_count(), m.edge_count(), m.face_count()),
            (4, 6, 4)
        );
        assert_eq!(m.euler_characteristic(), 2);
        assert_eq!(m.genus(), Some(0));
        assert!(m.signed_volume() > 0.0);
    }

    #[test]
    fn broken_twin_is_detected() {
        let mut m = tetra();
        m.halfedges[0].twin = Some(HalfEdgeId(2));
        assert!(matches!(m.validate(), Err(MeshError::Corrupt(_))));
    }

    #[test]
    fn broken_next_prev_is_detected() {
        let mut m = tetra();
        m.halfedges[0].prev = HalfEdgeId(5);
        assert!(matches!(m.validate(), Err(MeshError::Corrupt(_))));
    }

    #[test]
    fn out_of_range_index_is_detected_without_panic() {
        let mut m = tetra();
        m.halfedges[3].next = HalfEdgeId(999);
        assert!(matches!(m.validate(), Err(MeshError::Corrupt(_))));
    }

    #[test]
    fn foreign_face_loop_is_detected() {
        let mut m = tetra();
        m.face_halfedge[0] = HalfEdgeId(4);
        assert!(matches!(m.validate(), Err(MeshError::Corrupt(_))));
    }

    #[test]
    fn degenerate_face_is_detected() {
        let mut m = tetra();
        m.positions[1] = m.positions[0];
        assert!(matches!(m.validate(), Err(MeshError::Corrupt(_))));
    }

    #[test]
    fn non_finite_position_is_detected() {
        let mut m = tetra();
        m.positions[2].x = f64::NAN;
        assert_eq!(
            m.validate(),
            Err(MeshError::NonFinitePosition { vertex: 2 })
        );
    }
}
