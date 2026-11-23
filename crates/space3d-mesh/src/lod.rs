//! Level of detail for plain meshes: a coarser [`FlatMesh`] made by vertex clustering.
//!
//! The bounding box is cut into a regular grid; every vertex of a cell merges into one (the
//! average of the cell's vertices) and the triangles that collapse are dropped. The surviving
//! triangles keep the normal, the UV and the face id of the one they come from, so flat shading,
//! per-face materials and the UV mapping read the same at a distance. Everything is
//! deterministic: cells and vertices are numbered in order of first appearance.

use std::collections::{HashMap, HashSet};

use crate::flat::FlatMesh;

impl FlatMesh {
    /// A coarser copy of the mesh: the longest side of the bounding box is cut into `cells`
    /// cells (at least 1), so a pixel error of `size / cells`, give or take. May have no
    /// triangle at all when the whole mesh falls in a few cells; the face ids and the closed flag
    /// are those of the source.
    pub fn simplified(&self, cells: u32) -> FlatMesh {
        let mut out = FlatMesh {
            closed: self.closed,
            ..FlatMesh::default()
        };
        let Some((lo, extent)) = self.bounds() else {
            return out;
        };
        let side = extent.iter().copied().fold(0.0f32, f32::max);
        if side <= 0.0 || !side.is_finite() {
            return out;
        }
        let inverse = cells.max(1) as f32 / side;
        let cell_of = |p: &[f32; 3]| -> [i32; 3] {
            // `as` saturates, so a stray non-finite position cannot index out of range.
            std::array::from_fn(|k| ((p[k] - lo[k]) * inverse).floor() as i32)
        };

        // Corners at the same place are one vertex; a vertex goes to the cluster of its cell.
        let mut vertex_of: HashMap<[u32; 3], usize> = HashMap::new();
        let mut cluster_of_cell: HashMap<[i32; 3], usize> = HashMap::new();
        let mut cluster_of_vertex: Vec<usize> = Vec::new();
        let mut sums: Vec<([f64; 3], u32)> = Vec::new();
        let corner_cluster: Vec<usize> = self
            .positions
            .iter()
            .map(|p| {
                let key = p.map(f32::to_bits);
                let next = cluster_of_vertex.len();
                let vertex = *vertex_of.entry(key).or_insert(next);
                if vertex == next {
                    let cells_so_far = cluster_of_cell.len();
                    let cluster = *cluster_of_cell.entry(cell_of(p)).or_insert(cells_so_far);
                    if cluster == sums.len() {
                        sums.push(([0.0; 3], 0));
                    }
                    cluster_of_vertex.push(cluster);
                    let (sum, count) = &mut sums[cluster];
                    for k in 0..3 {
                        sum[k] += f64::from(p[k]);
                    }
                    *count += 1;
                }
                cluster_of_vertex[vertex]
            })
            .collect();
        let centres: Vec<[f32; 3]> = sums
            .iter()
            .map(|(sum, count)| sum.map(|s| (s / f64::from(*count)) as f32))
            .collect();

        let mut seen: HashSet<[usize; 3]> = HashSet::new();
        for tri in self.indices.as_chunks::<3>().0 {
            let corners = tri.map(|i| i as usize);
            let c = corners.map(|i| corner_cluster[i]);
            if c[0] == c[1] || c[1] == c[2] || c[0] == c[2] {
                continue;
            }
            // The same three clusters in the same order are one triangle seen twice.
            let first = (0..3).min_by_key(|&k| c[k]).unwrap_or(0);
            if !seen.insert([c[first], c[(first + 1) % 3], c[(first + 2) % 3]]) {
                continue;
            }
            for (i, cluster) in corners.into_iter().zip(c) {
                out.indices
                    .push(u32::try_from(out.positions.len()).expect("mesh fits u32 indices"));
                out.positions.push(centres[cluster]);
                out.normals.push(self.normals[i]);
                out.hull_dirs.push(self.hull_dirs[i]);
                out.uvs.push(self.uvs[i]);
                out.face_ids.push(self.face_ids[i]);
            }
        }
        out
    }

    /// Lowest corner and size of the bounding box; `None` for an empty mesh.
    fn bounds(&self) -> Option<([f32; 3], [f32; 3])> {
        let first = self.positions.first()?;
        let (mut lo, mut hi) = (*first, *first);
        for p in &self.positions {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        Some((lo, std::array::from_fn(|k| hi[k] - lo[k])))
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use crate::primitives;

    fn ball() -> super::FlatMesh {
        primitives::uv_sphere(1.0, 48, 24).unwrap().flat_mesh()
    }

    fn triangles(mesh: &super::FlatMesh) -> usize {
        mesh.indices.len() / 3
    }

    #[test]
    fn fewer_cells_make_fewer_triangles() {
        let ball = ball();
        let (a, b, c) = (ball.simplified(24), ball.simplified(12), ball.simplified(6));
        assert!(triangles(&a) < triangles(&ball), "{}", triangles(&a));
        assert!(triangles(&b) < triangles(&a), "{}", triangles(&b));
        assert!(triangles(&c) < triangles(&b), "{}", triangles(&c));
        assert!(triangles(&c) > 0);
    }

    #[test]
    fn the_result_is_deterministic() {
        let ball = ball();
        assert_eq!(ball.simplified(12), ball.simplified(12));
    }

    #[test]
    fn corner_arrays_stay_in_step_and_indices_in_range() {
        let small = ball().simplified(10);
        let n = small.positions.len();
        assert_eq!(n, small.normals.len());
        assert_eq!(n, small.hull_dirs.len());
        assert_eq!(n, small.uvs.len());
        assert_eq!(n, small.face_ids.len());
        assert_eq!(small.indices.len(), n);
        assert!(small.indices.iter().all(|&i| (i as usize) < n));
    }

    #[test]
    fn faces_keep_their_ids_and_the_shape_stays_inside_its_box() {
        let ball = ball();
        let small = ball.simplified(10);
        let source: std::collections::HashSet<_> = ball.face_ids.iter().collect();
        assert!(small.face_ids.iter().all(|id| source.contains(id)));
        // Averages stay inside the hull of the originals, so inside the box of a unit sphere.
        assert!(
            small
                .positions
                .iter()
                .all(|p| p.iter().all(|c| c.abs() <= 1.0 + 1e-6))
        );
    }

    #[test]
    fn no_triangle_is_degenerate_or_repeated() {
        let small = ball().simplified(10);
        let mut seen = std::collections::HashSet::new();
        for tri in small.indices.as_chunks::<3>().0 {
            let p: [[u32; 3]; 3] =
                std::array::from_fn(|k| small.positions[tri[k] as usize].map(f32::to_bits));
            assert!(p[0] != p[1] && p[1] != p[2] && p[0] != p[2]);
            let mut key = p;
            key.sort_unstable();
            // A sphere has no two triangles on the same three points.
            assert!(seen.insert(key), "repeated triangle");
        }
    }

    #[test]
    fn one_cell_collapses_everything_and_empty_stays_empty() {
        assert!(ball().simplified(1).indices.is_empty());
        assert!(super::FlatMesh::default().simplified(8).indices.is_empty());
        // A cell count of zero is taken as one.
        assert!(ball().simplified(0).indices.is_empty());
    }

    #[test]
    fn a_flat_mesh_keeps_its_plane() {
        let plane = primitives::plane(4.0, 4.0, 16, 16).unwrap().flat_mesh();
        let small = plane.simplified(4);
        assert!(!small.indices.is_empty());
        assert!(triangles(&small) < triangles(&plane));
        let y0 = plane.positions[0][1];
        assert!(small.positions.iter().all(|p| (p[1] - y0).abs() < 1e-6));
    }

    #[test]
    fn the_closed_flag_is_kept() {
        let cube = primitives::cuboid(DVec3::splat(2.0)).unwrap().flat_mesh();
        assert_eq!(cube.simplified(4).closed, cube.closed);
    }
}
