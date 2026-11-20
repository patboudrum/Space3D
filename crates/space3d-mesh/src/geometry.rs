//! Geometric queries on a [`HalfEdgeMesh`]: normals, areas, volume, bounds, triangulation.

use glam::DVec3;

use crate::error::MeshError;
use crate::halfedge::{FaceId, HalfEdgeMesh, VertexId};
use crate::problem::SelectionProblem;

impl HalfEdgeMesh {
    /// Area vector of a face (normal scaled by the polygon area), robust for non-planar polygons.
    pub fn face_area_vector(&self, f: FaceId) -> DVec3 {
        let vs = self.face_vertices(f);
        let p0 = self.position(vs[0]);
        let mut sum = DVec3::ZERO;
        for pair in vs[1..].windows(2) {
            sum += (self.position(pair[0]) - p0).cross(self.position(pair[1]) - p0);
        }
        sum * 0.5
    }

    /// Unit normal of a face (zero for a degenerate face).
    pub fn face_normal(&self, f: FaceId) -> DVec3 {
        self.face_area_vector(f).normalize_or_zero()
    }

    /// Area of a face.
    pub fn face_area(&self, f: FaceId) -> f64 {
        self.face_area_vector(f).length()
    }

    /// Average of a face's vertex positions.
    pub fn face_centroid(&self, f: FaceId) -> DVec3 {
        let vs = self.face_vertices(f);
        vs.iter().map(|&v| self.position(v)).sum::<DVec3>() / vs.len() as f64
    }

    /// Signed volume enclosed by the faces: positive when they are oriented outward. Only
    /// meaningful for a closed mesh.
    pub fn signed_volume(&self) -> f64 {
        let Some(&origin) = self.positions.first() else {
            return 0.0;
        };
        let mut six_volumes = 0.0;
        for f in self.faces() {
            let vs = self.face_vertices(f);
            let a = self.position(vs[0]) - origin;
            for pair in vs[1..].windows(2) {
                let b = self.position(pair[0]) - origin;
                let c = self.position(pair[1]) - origin;
                six_volumes += a.dot(b.cross(c));
            }
        }
        six_volumes / 6.0
    }

    /// Total surface area.
    pub fn surface_area(&self) -> f64 {
        self.faces().map(|f| self.face_area(f)).sum()
    }

    /// Axis-aligned bounding box `(min, max)`, `None` for an empty mesh.
    pub fn bounds(&self) -> Option<(DVec3, DVec3)> {
        let first = *self.positions.first()?;
        Some(
            self.positions
                .iter()
                .fold((first, first), |(lo, hi), &p| (lo.min(p), hi.max(p))),
        )
    }

    /// Fan triangulation of every face (correct for convex faces), in face order. Winding is kept.
    pub fn triangulate(&self) -> Vec<[VertexId; 3]> {
        let mut out = Vec::new();
        for f in self.faces() {
            let vs = self.face_vertices(f);
            for pair in vs[1..].windows(2) {
                out.push([vs[0], pair[0], pair[1]]);
            }
        }
        out
    }

    /// A copy of the mesh with `map` applied to the position of each listed vertex. The topology
    /// is untouched, so nothing is rebuilt (cheap enough to run on every frame of a drag).
    /// Fails if a vertex does not exist or a new position is not finite.
    pub fn with_moved_vertices(
        &self,
        vertices: &[VertexId],
        map: impl Fn(DVec3) -> DVec3,
    ) -> Result<Self, MeshError> {
        let mut out = self.clone();
        for &v in vertices {
            let slot = out
                .positions
                .get_mut(v.index())
                .ok_or(MeshError::InvalidSelection {
                    problem: SelectionProblem::VertexMissing,
                })?;
            *slot = map(*slot);
            if !slot.is_finite() {
                return Err(MeshError::NonFinitePosition { vertex: v.0 });
            }
        }
        Ok(out)
    }
}
