//! Modeling symmetry: editing a face, an edge or a vertex also edits its mirror image.
//!
//! The mirror plane goes through the origin of the node's local space, perpendicular to a
//! coordinate [`Axis`] (a mesh made with a Mirror modifier baked by "Apply" is symmetric about
//! exactly that plane). The counterpart of an element is found by position, so nothing is stored
//! in the project: a mesh that is not symmetric simply has no counterparts and edits as usual.
//!
//! Operators (extrude, inset, bevel) work on the *expanded* selection ([`mirrored_faces`],
//! [`mirrored_elements`]). A gizmo move cannot do that, since the mirror image must move by the
//! mirrored transform: see [`transform_faces_symmetric`] and [`transform_elements_symmetric`].

use std::collections::{BTreeSet, HashMap};

use glam::{DMat4, DVec3};
use space3d_mesh::{Axis, FaceId, HalfEdgeMesh, VertexId};

use crate::element_ops::{ElementSelection, edge_key, find_halfedge, moved_vertices};
use crate::mesh_ops::{selected_faces, unique_vertices};
use crate::scene::{NodeId, Scene, SceneError};
use crate::shared_mesh::SharedMesh;

/// Two vertices closer than this fraction of the mesh's bounding-box diagonal are the same point.
const RELATIVE_TOLERANCE: f64 = 1e-6;

/// Smallest tolerance, for meshes that are a single point.
const MIN_TOLERANCE: f64 = 1e-9;

/// The mirror image of every vertex of a mesh about a plane through the origin.
struct Counterparts {
    axis: Axis,
    tolerance: f64,
    /// For each vertex, the vertex at its reflected position (itself when it is on the plane).
    partner: Vec<Option<u32>>,
}

impl Counterparts {
    fn new(mesh: &HalfEdgeMesh, axis: Axis) -> Self {
        let positions = mesh.positions();
        let (lo, hi) = positions.iter().fold(
            (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)),
            |(lo, hi), &p| (lo.min(p), hi.max(p)),
        );
        let diagonal = if positions.is_empty() {
            0.0
        } else {
            (hi - lo).length()
        };
        let tolerance = (diagonal * RELATIVE_TOLERANCE).max(MIN_TOLERANCE);
        let cell = 2.0 * tolerance;
        let key = |p: DVec3| [0, 1, 2].map(|i| (p[i] / cell).floor() as i64);
        // Vertices by grid cell, in index order: the lookup below never depends on map order.
        let mut grid: HashMap<[i64; 3], Vec<u32>> = HashMap::new();
        for (i, &p) in positions.iter().enumerate() {
            grid.entry(key(p)).or_default().push(i as u32);
        }
        let partner = positions
            .iter()
            .map(|&p| {
                let mirrored = reflect(p, axis);
                let [cx, cy, cz] = key(mirrored);
                let mut best: Option<(f64, u32)> = None;
                for (dx, dy, dz) in cube_offsets() {
                    let Some(list) = grid.get(&[cx + dx, cy + dy, cz + dz]) else {
                        continue;
                    };
                    for &candidate in list {
                        let d = positions[candidate as usize].distance(mirrored);
                        // Strictly closer, so that on a tie the lowest index stays.
                        if d <= tolerance
                            && best.is_none_or(|(b, i)| d < b || (d == b && candidate < i))
                        {
                            best = Some((d, candidate));
                        }
                    }
                }
                best.map(|(_, v)| v)
            })
            .collect();
        Self {
            axis,
            tolerance,
            partner,
        }
    }

    fn of(&self, v: u32) -> Option<u32> {
        self.partner.get(v as usize).copied().flatten()
    }

    /// Whether position `p` is on the mirror plane (it is then its own counterpart).
    fn on_plane(&self, p: DVec3) -> bool {
        2.0 * p[self.axis as usize].abs() <= self.tolerance
    }

    /// `delta` as seen from the other side of the plane: reflect, transform, reflect back.
    fn mirrored_delta(&self, delta: DMat4) -> DMat4 {
        let mut scale = DVec3::ONE;
        scale[self.axis as usize] = -1.0;
        let reflection = DMat4::from_scale(scale);
        reflection * delta * reflection
    }
}

fn reflect(p: DVec3, axis: Axis) -> DVec3 {
    let mut q = p;
    q[axis as usize] = -q[axis as usize];
    q
}

fn cube_offsets() -> impl Iterator<Item = (i64, i64, i64)> {
    (-1..=1).flat_map(|x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| (x, y, z))))
}

/// `list` followed by what `extra` yields that it does not hold yet, each once.
fn with_extra(list: &[u32], extra: impl IntoIterator<Item = u32>) -> Vec<u32> {
    let mut seen: BTreeSet<u32> = list.iter().copied().collect();
    let mut out = list.to_vec();
    out.extend(extra.into_iter().filter(|&x| seen.insert(x)));
    out
}

/// `faces` plus the mirror image of each (a face whose vertices are the reflections of its own,
/// possibly itself). Without an axis, or when nothing is symmetric, `faces` unchanged. The
/// original faces come first, in their order.
pub fn mirrored_faces(
    scene: &Scene,
    node: NodeId,
    faces: &[u32],
    axis: Option<Axis>,
) -> Result<Vec<u32>, SceneError> {
    let Some(axis) = axis else {
        return Ok(faces.to_vec());
    };
    let (mesh, _) = selected_faces(scene, node, faces)?;
    Ok(with_extra(faces, mirror_faces(mesh, faces, axis)))
}

fn mirror_faces(mesh: &HalfEdgeMesh, faces: &[u32], axis: Axis) -> Vec<u32> {
    let counterparts = Counterparts::new(mesh, axis);
    let sorted_vertices = |f: u32| {
        let mut v: Vec<u32> = mesh
            .face_vertices(FaceId::from_index(f as usize))
            .iter()
            .map(|v| v.index() as u32)
            .collect();
        v.sort_unstable();
        v
    };
    let mut by_vertices: HashMap<Vec<u32>, u32> = HashMap::new();
    for f in 0..mesh.face_count() as u32 {
        by_vertices.entry(sorted_vertices(f)).or_insert(f);
    }
    faces
        .iter()
        .filter_map(|&f| {
            let mut image = sorted_vertices(f)
                .into_iter()
                .map(|v| counterparts.of(v))
                .collect::<Option<Vec<_>>>()?;
            image.sort_unstable();
            by_vertices.get(&image).copied()
        })
        .collect()
}

/// `sel` plus the mirror image of each selected edge (the edge between the counterparts of its
/// ends, when the mesh has one) and vertex. Without an axis, `sel` unchanged.
pub fn mirrored_elements(
    scene: &Scene,
    node: NodeId,
    sel: &ElementSelection,
    axis: Option<Axis>,
) -> Result<ElementSelection, SceneError> {
    let Some(axis) = axis else {
        return Ok(sel.clone());
    };
    let (mesh, _) = moved_vertices(scene, node, sel)?;
    let counterparts = Counterparts::new(mesh, axis);
    let mut out = sel.clone();
    for &(a, b) in &sel.edges {
        if let (Some(pa), Some(pb)) = (counterparts.of(a), counterparts.of(b))
            && pa != pb
            && find_halfedge(mesh, edge_key(pa, pb)).is_some()
            && !out.edges.contains(&edge_key(pa, pb))
        {
            out.edges.push(edge_key(pa, pb));
        }
    }
    for &v in &sel.vertices {
        if let Some(p) = counterparts.of(v)
            && !out.vertices.contains(&p)
        {
            out.vertices.push(p);
        }
    }
    Ok(out)
}

/// `mesh` with `vertices` moved by `delta` and, when `axis` is set, their counterparts moved by
/// the mirrored transform. A counterpart that is itself in `vertices` moves by `delta` like the
/// others (it was selected on purpose); a vertex on the plane stays on it.
fn move_with_mirror(
    mesh: &HalfEdgeMesh,
    vertices: &[VertexId],
    delta: DMat4,
    axis: Option<Axis>,
) -> Result<HalfEdgeMesh, SceneError> {
    let err = |e: space3d_mesh::MeshError| SceneError::MeshEdit(e.to_string());
    let Some(axis) = axis else {
        return mesh
            .with_moved_vertices(vertices, |p| delta.transform_point3(p))
            .map_err(err);
    };
    let counterparts = Counterparts::new(mesh, axis);
    let direct: BTreeSet<u32> = vertices.iter().map(|v| v.index() as u32).collect();
    let others: Vec<VertexId> = vertices
        .iter()
        .filter_map(|v| counterparts.of(v.index() as u32))
        .filter(|p| !direct.contains(p))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|p| VertexId::from_index(p as usize))
        .collect();
    let mirrored = counterparts.mirrored_delta(delta);
    let keep_on_plane = |p: DVec3, q: DVec3| {
        if counterparts.on_plane(p) {
            let mut flat = q;
            flat[axis as usize] = 0.0;
            flat
        } else {
            q
        }
    };
    mesh.with_moved_vertices(vertices, |p| keep_on_plane(p, delta.transform_point3(p)))
        .and_then(|m| {
            m.with_moved_vertices(&others, |p| keep_on_plane(p, mirrored.transform_point3(p)))
        })
        .map_err(err)
}

/// [`transform_faces`](crate::transform_faces) that, with an `axis`, also moves the mirror image
/// of the faces by the mirrored `delta`. The scene is not modified.
pub fn transform_faces_symmetric(
    scene: &Scene,
    node: NodeId,
    faces: &[u32],
    delta: DMat4,
    axis: Option<Axis>,
) -> Result<SharedMesh, SceneError> {
    let (mesh, ids) = selected_faces(scene, node, faces)?;
    Ok(SharedMesh::new(move_with_mirror(
        mesh,
        &unique_vertices(mesh, &ids),
        delta,
        axis,
    )?))
}

/// [`transform_elements`](crate::transform_elements) that, with an `axis`, also moves the mirror
/// image of the selection by the mirrored `delta`. The scene is not modified.
pub fn transform_elements_symmetric(
    scene: &Scene,
    node: NodeId,
    sel: &ElementSelection,
    delta: DMat4,
    axis: Option<Axis>,
) -> Result<SharedMesh, SceneError> {
    let (mesh, vertices) = moved_vertices(scene, node, sel)?;
    Ok(SharedMesh::new(move_with_mirror(
        mesh, &vertices, delta, axis,
    )?))
}
