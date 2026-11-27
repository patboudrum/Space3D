//! Stored shading normals: one per face corner, kept next to the topology.
//!
//! Most meshes have none and are shown flat, one normal per face. A mesh read from a file that
//! carries normals (OBJ `vn`, glTF `NORMAL`) keeps them, so a smooth surface stays smooth and a
//! hard edge stays hard. Like the UVs ([`crate::corner_uv`]) the layer is part of the immutable
//! mesh: every operator rebuilds its result with [`HalfEdgeMesh::from_polygons`], which starts
//! without normals, so an edit that changes the topology falls back to flat shading instead of
//! showing stale directions.

use glam::Vec3;

use crate::halfedge::{HalfEdgeId, HalfEdgeMesh};

impl HalfEdgeMesh {
    /// Gives the mesh one shading normal per half-edge (`normals[h]` is the normal of the corner
    /// where half-edge `h` starts, so the faces' corners come one face after the other, in face
    /// order). Each is normalised (one that already is stays as it is); a zero-length one is kept as zero and read as "the face's own
    /// normal". Meant for whoever has just built the mesh (importers, file readers).
    ///
    /// Returns `false`, leaving the mesh as it was, when the count is not
    /// [`Self::halfedge_count`] or a component is not finite.
    pub fn set_corner_normals(&mut self, normals: Vec<[f32; 3]>) -> bool {
        let valid = normals.len() == self.halfedges.len()
            && normals.iter().flatten().all(|c| c.is_finite());
        if valid {
            self.corner_normals = Some(
                normals
                    .into_iter()
                    .map(|n| {
                        let v = Vec3::from(n);
                        // Already unit: left alone, so storing what was read back is exact.
                        if (v.length_squared() - 1.0).abs() < 1e-6 {
                            n
                        } else {
                            v.normalize_or_zero().to_array()
                        }
                    })
                    .collect(),
            );
        }
        valid
    }

    /// Whether the mesh carries its own shading normals.
    pub fn has_corner_normals(&self) -> bool {
        self.corner_normals.is_some()
    }

    /// The stored normals, one per half-edge (see [`Self::set_corner_normals`]).
    pub fn corner_normals(&self) -> Option<&[[f32; 3]]> {
        self.corner_normals.as_deref()
    }

    /// Stored normal of the corner where `h` starts.
    pub fn corner_normal(&self, h: HalfEdgeId) -> Option<[f32; 3]> {
        self.corner_normals.as_ref().map(|n| n[h.index()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives;

    #[test]
    fn a_mesh_starts_without_normals() {
        let cube = primitives::cube(1.0).unwrap();
        assert!(!cube.has_corner_normals());
        assert_eq!(cube.corner_normals(), None);
        assert!(!cube.flat_mesh().custom_normals);
    }

    #[test]
    fn normals_must_match_the_corners_and_be_finite() {
        let mut cube = primitives::cube(1.0).unwrap();
        let n = cube.halfedge_count();
        assert!(!cube.set_corner_normals(vec![[0.0, 1.0, 0.0]; n - 1]));
        assert!(!cube.set_corner_normals(vec![[0.0, 1.0, 0.0]; n + 1]));
        let mut bad = vec![[0.0, 1.0, 0.0]; n];
        bad[3][2] = f32::INFINITY;
        assert!(!cube.set_corner_normals(bad));
        assert!(
            !cube.has_corner_normals(),
            "a refusal leaves the mesh as it was"
        );
        assert!(cube.set_corner_normals(vec![[0.0, 3.0, 0.0]; n]));
        assert_eq!(
            cube.corner_normal(HalfEdgeId::from_index(n - 1)),
            Some([0.0, 1.0, 0.0]),
            "stored normalised"
        );
    }

    #[test]
    fn rebuilding_from_polygons_drops_the_normals() {
        let mut cube = primitives::cube(1.0).unwrap();
        let n = cube.halfedge_count();
        assert!(cube.set_corner_normals(vec![[0.0, 1.0, 0.0]; n]));
        let (positions, faces) = cube.to_polygons();
        let rebuilt = HalfEdgeMesh::from_polygons(&positions, &faces).unwrap();
        assert!(!rebuilt.has_corner_normals());
        assert!(cube.has_corner_normals());
    }

    /// The corners of a cube with the normals of the sphere it stands for (position direction).
    fn smoothed_cube() -> HalfEdgeMesh {
        let mut cube = primitives::cube(2.0).unwrap();
        let normals = cube
            .flat_mesh()
            .positions
            .iter()
            .map(|p| Vec3::from(*p).normalize().to_array())
            .collect();
        assert!(cube.set_corner_normals(normals));
        cube
    }

    #[test]
    fn flat_mesh_uses_stored_normals_and_keeps_the_flat_ones_otherwise() {
        let plain = primitives::cube(2.0).unwrap().flat_mesh();
        let smooth = smoothed_cube().flat_mesh();
        assert!(smooth.custom_normals && !plain.custom_normals);
        for (p, n) in smooth.positions.iter().zip(&smooth.normals) {
            let expected = Vec3::from(*p).normalize();
            assert!((Vec3::from(*n) - expected).length() < 1e-6, "{p:?} {n:?}");
        }
        assert_ne!(smooth.normals, plain.normals);
        assert_eq!(smooth.positions, plain.positions);
    }

    #[test]
    fn a_face_whose_normals_point_inwards_is_turned_round_and_a_zero_one_is_the_faces_own() {
        let plain = primitives::cube(2.0).unwrap().flat_mesh();
        let mut cube = primitives::cube(2.0).unwrap();
        let n = cube.halfedge_count();
        // Every normal inverted, except the first corner of the first face: zero.
        let mut normals: Vec<[f32; 3]> = plain.normals.iter().map(|v| v.map(|c| -c)).collect();
        normals[0] = [0.0; 3];
        assert_eq!(normals.len(), n);
        assert!(cube.set_corner_normals(normals));
        let flat = cube.flat_mesh();
        // Inverted normals agree with the winding again, and the zero one is the face's.
        assert_eq!(flat.normals, plain.normals);
    }
}
