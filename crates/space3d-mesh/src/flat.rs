//! Flat-shaded triangle soup for rendering, and ray casting against a mesh.

use glam::{DVec3, Vec3};

use crate::halfedge::{FaceId, HalfEdgeId, HalfEdgeMesh};
use crate::uv::triplanar_uv;

/// Triangles ready for the GPU: every corner is emitted separately so each face keeps its own
/// flat normal. All arrays have one entry per corner, except `indices`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FlatMesh {
    /// Corner positions.
    pub positions: Vec<[f32; 3]>,
    /// Shading normal of the corner: the flat normal of its face, or the mesh's stored one (see
    /// [`HalfEdgeMesh::set_corner_normals`]) when it has them.
    pub normals: Vec<[f32; 3]>,
    /// `true` when `normals` are the mesh's own smooth ones rather than the faces' flat ones: a
    /// renderer must then not smooth them again (the path tracer's crease-angle smoothing).
    pub custom_normals: bool,
    /// Smooth direction of the underlying mesh vertex (average of its face normals), used to
    /// inflate the silhouette outline without tearing it open at hard edges.
    pub hull_dirs: Vec<[f32; 3]>,
    /// UV of the corner: the mesh's stored one (see [`HalfEdgeMesh::with_corner_uvs`]) or, without,
    /// the triplanar one (see [`triplanar_uv`]) in object-local units.
    pub uvs: Vec<[f32; 2]>,
    /// Index of the half-edge mesh face the corner belongs to (for face highlighting).
    pub face_ids: Vec<u32>,
    /// Triangle list indexing the corner arrays.
    pub indices: Vec<u32>,
    /// `true` when the surface has no boundary (outlines can then hide the front faces).
    pub closed: bool,
}

/// Nearest intersection of a ray with a mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RayHit {
    /// The face that was hit.
    pub face: FaceId,
    /// Ray parameter of the hit (`origin + dir * t`).
    pub t: f64,
}

fn arr(v: DVec3) -> [f32; 3] {
    v.as_vec3().to_array()
}

impl HalfEdgeMesh {
    /// Flat-shaded triangles of the whole mesh (fan triangulation, winding kept).
    pub fn flat_mesh(&self) -> FlatMesh {
        let vertex_dirs: Vec<DVec3> = self
            .vertices()
            .map(|v| {
                let sum: DVec3 = self
                    .vertex_faces(v)
                    .into_iter()
                    .map(|f| self.face_area_vector(f))
                    .sum();
                sum.normalize_or_zero()
            })
            .collect();
        let mut out = FlatMesh {
            closed: self.is_closed(),
            custom_normals: self.has_corner_normals(),
            ..FlatMesh::default()
        };
        for f in self.faces() {
            let face_normal = self.face_normal(f);
            let halfedges = self.face_halfedges(f);
            let normals = self.corner_shading(&halfedges, face_normal);
            let corners: Vec<_> = halfedges.iter().map(|&h| self.origin(h)).collect();
            let base = u32::try_from(out.positions.len()).expect("mesh fits u32 indices");
            for ((&v, &h), &normal) in corners.iter().zip(&halfedges).zip(&normals) {
                out.positions.push(arr(self.position(v)));
                out.normals.push(normal);
                out.hull_dirs.push(arr(vertex_dirs[v.index()]));
                out.uvs.push(
                    self.corner_uv(h)
                        .unwrap_or_else(|| triplanar_uv(self.position(v), face_normal)),
                );
                out.face_ids.push(f.index() as u32);
            }
            for k in 1..corners.len() as u32 - 1 {
                out.indices.extend([base, base + k, base + k + 1]);
            }
        }
        out
    }

    /// The shading normals of the corners of one face: the flat `face_normal` for all, or the
    /// stored ones. Stored normals that mostly point against the face (a file wound the other way
    /// round, or a face the importer re-wound) are all turned round, and a zero one is the face's.
    fn corner_shading(&self, halfedges: &[HalfEdgeId], face_normal: DVec3) -> Vec<[f32; 3]> {
        let own = face_normal.as_vec3();
        let Some(stored) = &self.corner_normals else {
            return vec![own.to_array(); halfedges.len()];
        };
        let corners: Vec<Vec3> = halfedges
            .iter()
            .map(|h| Vec3::from(stored[h.index()]))
            .collect();
        let agreement: f32 = corners.iter().map(|n| n.dot(own)).sum();
        let side = if agreement < 0.0 { -1.0 } else { 1.0 };
        corners
            .iter()
            .map(|&n| if n == Vec3::ZERO { own } else { n * side }.to_array())
            .collect()
    }

    /// Nearest face hit by the ray `origin + t * dir` (`t > 0`), both sides of a face count.
    pub fn raycast(&self, origin: DVec3, dir: DVec3) -> Option<RayHit> {
        let mut best: Option<RayHit> = None;
        for f in self.faces() {
            let vs = self.face_vertices(f);
            let p0 = self.position(vs[0]);
            for pair in vs[1..].windows(2) {
                let hit = ray_triangle(
                    origin,
                    dir,
                    p0,
                    self.position(pair[0]),
                    self.position(pair[1]),
                );
                if let Some(t) = hit
                    && best.is_none_or(|b| t < b.t)
                {
                    best = Some(RayHit { face: f, t });
                }
            }
        }
        best
    }
}

/// Möller–Trumbore ray / triangle intersection, double sided. Returns the ray parameter.
fn ray_triangle(origin: DVec3, dir: DVec3, a: DVec3, b: DVec3, c: DVec3) -> Option<f64> {
    const EPS: f64 = 1e-12;
    let (e1, e2) = (b - a, c - a);
    let p = dir.cross(e2);
    let det = e1.dot(p);
    if det.abs() < EPS {
        return None;
    }
    let inv = 1.0 / det;
    let s = origin - a;
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = dir.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(q) * inv;
    (t > EPS).then_some(t)
}

impl FlatMesh {
    /// Number of triangles.
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// Position of corner `i` as a glam vector.
    pub fn position(&self, i: usize) -> Vec3 {
        Vec3::from(self.positions[i])
    }
}
