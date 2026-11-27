//! Smooth shading normals: one per triangle corner, averaged over the neighbouring faces that
//! meet the triangle at less than a crease angle, packed into 32 bits each for the GPU.

use std::collections::HashMap;

use glam::{DMat3, DMat4, DVec3};
use space3d_mesh::FlatMesh;

/// Welds the corners of `mesh` that share a position and gives each of them the normal of its
/// surface: the average of the face normals around the vertex (weighted by the angle each face
/// spans there) over the faces within `crease_degrees` of the corner's own face. Sharper edges
/// stay hard; coplanar neighbours always count. Returns three unit normals per triangle (of
/// `mesh.indices`, in the mesh's space); a degenerate triangle gets zeros. Empty when
/// `crease_degrees <= 0` (flat shading). A mesh that carries its own normals
/// ([`FlatMesh::custom_normals`]) keeps them as they are: the crease angle only decides whether
/// smooth shading is on.
pub(crate) fn corner_normals(mesh: &FlatMesh, crease_degrees: f32) -> Vec<[DVec3; 3]> {
    if crease_degrees.is_nan() || crease_degrees <= 0.0 {
        return Vec::new();
    }
    if mesh.custom_normals {
        return mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                t.map(|i| {
                    let n = mesh.normals[i as usize];
                    DVec3::new(n[0].into(), n[1].into(), n[2].into())
                })
            })
            .collect();
    }
    let cos_crease = f64::from(crease_degrees).to_radians().cos();
    let point = |i: u32| {
        let p = mesh.positions[i as usize];
        DVec3::new(p[0].into(), p[1].into(), p[2].into())
    };
    let tris = mesh.indices.as_chunks::<3>().0;
    // Per triangle: its unit normal (zero if degenerate) and the angle at each corner.
    let faces: Vec<(DVec3, [f64; 3])> = tris
        .iter()
        .map(|t| {
            let p = t.map(point);
            let n = (p[1] - p[0]).cross(p[2] - p[0]);
            let n = if n.is_finite() {
                n.normalize_or_zero()
            } else {
                DVec3::ZERO
            };
            let angle = |k: usize| {
                let a = (p[(k + 1) % 3] - p[k]).normalize_or_zero();
                let b = (p[(k + 2) % 3] - p[k]).normalize_or_zero();
                a.dot(b).clamp(-1.0, 1.0).acos()
            };
            (n, [angle(0), angle(1), angle(2)])
        })
        .collect();
    // Corners by position (the bits, with -0 = +0): only ever looked up, never iterated, so
    // the result does not depend on the map's order.
    let key = |i: u32| mesh.positions[i as usize].map(|v| (v + 0.0).to_bits());
    let mut around: HashMap<[u32; 3], Vec<(usize, usize)>> = HashMap::new();
    for (t, tri) in tris.iter().enumerate() {
        if faces[t].0 != DVec3::ZERO {
            for (k, &i) in tri.iter().enumerate() {
                around.entry(key(i)).or_default().push((t, k));
            }
        }
    }
    tris.iter()
        .enumerate()
        .map(|(t, tri)| {
            let own = faces[t].0;
            if own == DVec3::ZERO {
                return [DVec3::ZERO; 3];
            }
            std::array::from_fn(|k| {
                let mut sum = DVec3::ZERO;
                for &(u, j) in &around[&key(tri[k])] {
                    let (n, angles) = faces[u];
                    if own.dot(n) >= cos_crease {
                        sum += n * angles[j];
                    }
                }
                sum.try_normalize().unwrap_or(own)
            })
        })
        .collect()
}

/// [`corner_normals`] of `mesh` as the shader reads them: carried to the world by the matrix
/// `m` (normals move with its inverse transpose) and packed. Empty (flat shading) when
/// `crease_degrees <= 0` or when `m` cannot be inverted.
pub(crate) fn packed_normals(mesh: &FlatMesh, crease_degrees: f32, m: DMat4) -> Vec<[u32; 3]> {
    let linear = DMat3::from_mat4(m).inverse().transpose();
    if !linear.is_finite() {
        return Vec::new();
    }
    let corners = corner_normals(mesh, crease_degrees);
    corners
        .iter()
        .map(|c| c.map(|n| encode((linear * n).normalize_or_zero())))
        .collect()
}

/// Packs a unit vector into 32 bits (octahedral map, 16 bits per axis); never returns 0, which
/// the shader reads as "no smooth normals".
pub(crate) fn encode(n: DVec3) -> u32 {
    let l1 = n.x.abs() + n.y.abs() + n.z.abs();
    if l1 <= 0.0 || !l1.is_finite() {
        return 1;
    }
    let (mut x, mut y) = (n.x / l1, n.y / l1);
    if n.z < 0.0 {
        let (fx, fy) = ((1.0 - y.abs()) * sign(x), (1.0 - x.abs()) * sign(y));
        (x, y) = (fx, fy);
    }
    let q = |v: f64| ((v * 0.5 + 0.5) * 65535.0).round().clamp(0.0, 65535.0) as u32;
    (q(x) | q(y) << 16).max(1)
}

/// The unit vector [`encode`] packed (the shader's `oct_decode`; the CPU tracer's too).
pub(crate) fn decode(code: u32) -> DVec3 {
    let f = |v: u32| f64::from(v) / 65535.0 * 2.0 - 1.0;
    let (x, y) = (f(code & 0xffff), f(code >> 16));
    let mut n = DVec3::new(x, y, 1.0 - x.abs() - y.abs());
    let t = (-n.z).max(0.0);
    n.x += if n.x >= 0.0 { -t } else { t };
    n.y += if n.y >= 0.0 { -t } else { t };
    n.normalize()
}

fn sign(v: f64) -> f64 {
    if v >= 0.0 { 1.0 } else { -1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use space3d_mesh::primitives;

    fn mesh(m: Result<space3d_mesh::HalfEdgeMesh, space3d_mesh::MeshError>) -> FlatMesh {
        m.expect("primitive").flat_mesh()
    }

    fn face_normal(m: &FlatMesh, t: usize) -> DVec3 {
        let p = |i: u32| {
            let v = m.positions[i as usize];
            DVec3::new(v[0].into(), v[1].into(), v[2].into())
        };
        let i = &m.indices[t * 3..t * 3 + 3];
        (p(i[1]) - p(i[0])).cross(p(i[2]) - p(i[0])).normalize()
    }

    #[test]
    fn octahedral_code_round_trips_every_direction() {
        let mut worst: f64 = 0.0;
        for i in 0..4000 {
            // A spiral over the sphere, poles and the lower hemisphere included.
            let z = 1.0 - 2.0 * (f64::from(i) + 0.5) / 4000.0;
            let a = f64::from(i) * 2.399_963;
            let r = (1.0 - z * z).sqrt();
            let n = DVec3::new(r * a.cos(), r * a.sin(), z);
            worst = worst.max(decode(encode(n)).angle_between(n));
        }
        for n in [
            DVec3::X,
            DVec3::NEG_X,
            DVec3::Y,
            DVec3::NEG_Y,
            DVec3::Z,
            DVec3::NEG_Z,
        ] {
            worst = worst.max(decode(encode(n)).angle_between(n));
            assert_ne!(encode(n), 0);
        }
        assert!(worst < 2e-4, "worst error {worst} rad");
    }

    #[test]
    fn a_cube_keeps_its_edges_hard() {
        let cube = mesh(primitives::cube(1.0));
        let normals = corner_normals(&cube, 30.0);
        assert_eq!(normals.len(), cube.indices.len() / 3);
        for (t, corners) in normals.iter().enumerate() {
            let face = face_normal(&cube, t);
            for n in corners {
                assert!(n.dot(face) > 0.999_999, "triangle {t}: {n} vs {face}");
            }
        }
    }

    #[test]
    fn a_sphere_gets_the_direction_of_its_surface() {
        let sphere = mesh(primitives::uv_sphere(2.0, 24, 12));
        let normals = corner_normals(&sphere, 30.0);
        let mut worst: f64 = 0.0;
        for (t, tri) in sphere.indices.as_chunks::<3>().0.iter().enumerate() {
            for (k, &i) in tri.iter().enumerate() {
                let p = sphere.positions[i as usize];
                let radial = DVec3::new(p[0].into(), p[1].into(), p[2].into()).normalize();
                worst = worst.max(normals[t][k].angle_between(radial));
            }
        }
        // 15 degrees between rings: the flat normals are up to 7.5 degrees off.
        assert!(worst < 0.5_f64.to_radians() * 3.0, "worst {worst} rad");
    }

    #[test]
    fn the_crease_angle_decides_between_hard_and_smooth() {
        // Two triangles sharing an edge, bent by 40 degrees.
        let bend = 40.0_f32.to_radians();
        let flat = FlatMesh {
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [-bend.cos(), 0.0, bend.sin()],
            ],
            normals: vec![[0.0; 3]; 6],
            custom_normals: false,
            hull_dirs: vec![[0.0; 3]; 6],
            uvs: vec![[0.0; 2]; 6],
            face_ids: vec![0, 0, 0, 1, 1, 1],
            indices: vec![0, 1, 2, 3, 4, 5],
            closed: false,
        };
        let hard = corner_normals(&flat, 30.0);
        assert!((hard[0][0] - face_normal(&flat, 0)).length() < 1e-9);
        let smooth = corner_normals(&flat, 50.0);
        // The shared edge's corners are bent half way; the free corners stay on their face's side.
        let angle = smooth[0][0].angle_between(face_normal(&flat, 0));
        assert!((angle - 20.0_f64.to_radians()).abs() < 0.02, "{angle}");
        assert_eq!(smooth[0][0], smooth[1][0]);
        assert!(corner_normals(&flat, 0.0).is_empty());
    }

    #[test]
    fn a_mesh_with_its_own_normals_keeps_them_whatever_the_crease_angle() {
        let mut cube = primitives::cube(2.0).expect("cube");
        let flat = cube.flat_mesh();
        let own: Vec<[f32; 3]> = flat
            .positions
            .iter()
            .map(|p| glam::Vec3::from(*p).normalize().to_array())
            .collect();
        assert!(cube.set_corner_normals(own.clone()));
        let smooth = cube.flat_mesh();
        for crease in [1.0, 30.0, 180.0] {
            let corners = corner_normals(&smooth, crease);
            for (tri, n) in smooth.indices.chunks(3).zip(&corners) {
                for (k, &i) in tri.iter().enumerate() {
                    let want = glam::Vec3::from(own[i as usize]).as_dvec3();
                    assert!((n[k] - want).length() < 1e-6, "crease {crease}");
                }
            }
        }
        // ... and with smoothing off the mesh is shaded flat, as before.
        assert!(corner_normals(&smooth, 0.0).is_empty());
        // Without them the cube's edges stay hard.
        let hard = corner_normals(&flat, 30.0);
        assert!((hard[0][0] - face_normal(&flat, 0)).length() < 1e-9);
    }
}
