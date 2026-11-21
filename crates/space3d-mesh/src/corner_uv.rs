//! Stored texture coordinates: one UV per face corner, kept next to the topology.
//!
//! Most meshes have none and are shown with the triplanar projection ([`crate::triplanar_uv`]).
//! A mesh read from a file that carries UVs keeps them, so a texture lands where the artist put
//! it. The layer is part of the (immutable) mesh: every operator rebuilds its result with
//! [`HalfEdgeMesh::from_polygons`], which starts without UVs, so an edit that changes the
//! topology falls back to the triplanar projection instead of showing stale coordinates.

use crate::halfedge::{HalfEdgeId, HalfEdgeMesh};

impl HalfEdgeMesh {
    /// Gives the mesh one UV per half-edge (`uvs[h]` is the UV of the corner where half-edge `h`
    /// starts, so the faces' corners come one face after the other, in face order). Meant for
    /// whoever has just built the mesh (importers, file readers).
    ///
    /// Returns `false`, leaving the mesh as it was, when the count is not
    /// [`Self::halfedge_count`] or a coordinate is not finite.
    pub fn set_corner_uvs(&mut self, uvs: Vec<[f32; 2]>) -> bool {
        let valid =
            uvs.len() == self.halfedges.len() && uvs.iter().flatten().all(|c| c.is_finite());
        if valid {
            self.corner_uvs = Some(uvs);
        }
        valid
    }

    /// Whether the mesh carries its own UVs.
    pub fn has_corner_uvs(&self) -> bool {
        self.corner_uvs.is_some()
    }

    /// The stored UVs, one per half-edge (see [`Self::set_corner_uvs`]).
    pub fn corner_uvs(&self) -> Option<&[[f32; 2]]> {
        self.corner_uvs.as_deref()
    }

    /// Stored UV of the corner where `h` starts.
    pub fn corner_uv(&self, h: HalfEdgeId) -> Option<[f32; 2]> {
        self.corner_uvs.as_ref().map(|uvs| uvs[h.index()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives;

    #[test]
    fn a_mesh_starts_without_uvs() {
        let cube = primitives::cube(1.0).unwrap();
        assert!(!cube.has_corner_uvs());
        assert_eq!(cube.corner_uvs(), None);
    }

    #[test]
    fn uvs_must_match_the_corners_and_be_finite() {
        let mut cube = primitives::cube(1.0).unwrap();
        let n = cube.halfedge_count();
        assert!(!cube.set_corner_uvs(vec![[0.0; 2]; n - 1]));
        assert!(!cube.set_corner_uvs(vec![[0.0; 2]; n + 1]));
        let mut bad = vec![[0.5; 2]; n];
        bad[3][1] = f32::NAN;
        assert!(!cube.set_corner_uvs(bad));
        assert!(
            !cube.has_corner_uvs(),
            "a refusal leaves the mesh as it was"
        );
        assert!(cube.set_corner_uvs(vec![[0.25, 0.75]; n]));
        assert_eq!(
            cube.corner_uv(HalfEdgeId::from_index(n - 1)),
            Some([0.25, 0.75])
        );
    }

    #[test]
    fn rebuilding_from_polygons_drops_the_uvs() {
        let mut cube = primitives::cube(1.0).unwrap();
        let n = cube.halfedge_count();
        assert!(cube.set_corner_uvs(vec![[0.5; 2]; n]));
        let (positions, faces) = cube.to_polygons();
        let rebuilt = HalfEdgeMesh::from_polygons(&positions, &faces).unwrap();
        assert!(!rebuilt.has_corner_uvs());
        assert!(cube.has_corner_uvs());
    }

    #[test]
    fn flat_mesh_uses_stored_uvs_and_falls_back_to_triplanar() {
        let plain = primitives::cube(1.0).unwrap();
        let mut textured = plain.clone();
        let uvs: Vec<[f32; 2]> = (0..textured.halfedge_count())
            .map(|i| [i as f32, 0.5])
            .collect();
        assert!(textured.set_corner_uvs(uvs));
        let flat = textured.flat_mesh();
        // The corners come face by face, in half-edge order.
        let expected: Vec<[f32; 2]> = (0..flat.uvs.len()).map(|i| [i as f32, 0.5]).collect();
        assert_eq!(flat.uvs, expected);
        assert_ne!(flat.uvs, plain.flat_mesh().uvs);
        assert_eq!(flat.positions, plain.flat_mesh().positions);
    }
}
