//! Mesh operators applied to a scene node's selected faces.
//!
//! This turns "extrude / inset / bevel the selected faces" into a new [`SharedMesh`] that a [`SetMesh`](crate::SetMesh) command can install.

use std::collections::BTreeSet;

use glam::{DMat4, DVec3};
use space3d_gen::{ScatterParams, scatter};
use space3d_mesh::{
    BevelShape, FaceId, HalfEdgeMesh, RegionMode, bevel_edges_shaped, extrude_faces, inset_faces,
    region_border,
};

use crate::scene::{NodeId, Scene, SceneError};
use crate::shared_mesh::SharedMesh;

/// An operator that edits the selected faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MeshOp {
    /// Push the face out (or in, if negative) along its normal, with walls.
    Extrude,
    /// Shrink the face inside its border, with a ring of quads around it.
    Inset,
    /// Chamfer the outline of the selection (every edge of a single face).
    Bevel,
}

/// Result of [`edit_faces`].
#[derive(Debug, Clone, PartialEq)]
pub struct MeshEdit {
    /// The edited mesh, ready for [`SetMesh`](crate::SetMesh).
    pub mesh: SharedMesh,
    /// Faces to keep selected (the moved, inner or shrunk faces).
    pub faces: Vec<u32>,
}

/// The mesh of base-mesh node `node` and the selection as mesh faces, checked.
pub(crate) fn selected_faces<'a>(
    scene: &'a Scene,
    node: NodeId,
    faces: &[u32],
) -> Result<(&'a HalfEdgeMesh, Vec<FaceId>), SceneError> {
    let mesh = scene
        .node(node)
        .ok_or(SceneError::NotFound(node))?
        .base_mesh()
        .ok_or(SceneError::NotAMesh(node))?;
    if faces.is_empty() {
        return Err(SceneError::MeshEdit("no face is selected".into()));
    }
    if faces.iter().any(|&f| f as usize >= mesh.face_count()) {
        return Err(SceneError::MeshEdit(
            "a selected face does not exist".into(),
        ));
    }
    // A face listed twice counts once.
    let mut seen = BTreeSet::new();
    let ids = faces
        .iter()
        .filter(|&&f| seen.insert(f))
        .map(|&f| FaceId::from_index(f as usize))
        .collect();
    Ok((mesh, ids))
}

/// Applies `op` with the given `amount` (distance, thickness or width, in local units) to the
/// `faces` of mesh node `node`. With [`RegionMode::Region`] faces that share an edge move together
/// (extrude, inset); with [`RegionMode::Individual`] each one on its own. The bevel works along the
/// outline of the selection in both modes. A face listed twice counts once. The scene is not
/// modified.
pub fn edit_faces(
    scene: &Scene,
    node: NodeId,
    faces: &[u32],
    op: MeshOp,
    amount: f64,
    mode: RegionMode,
) -> Result<MeshEdit, SceneError> {
    edit_faces_shaped(scene, node, faces, op, amount, mode, BevelShape::default())
}

/// [`edit_faces`] with the number of segments and the profile of the bevel (ignored by the other
/// operators).
pub fn edit_faces_shaped(
    scene: &Scene,
    node: NodeId,
    faces: &[u32],
    op: MeshOp,
    amount: f64,
    mode: RegionMode,
    shape: BevelShape,
) -> Result<MeshEdit, SceneError> {
    let (mesh, ids) = selected_faces(scene, node, faces)?;
    let result = match op {
        MeshOp::Extrude => extrude_faces(mesh, &ids, amount, mode),
        MeshOp::Inset => inset_faces(mesh, &ids, amount, mode),
        MeshOp::Bevel => bevel_edges_shaped(mesh, &region_border(mesh, &ids), amount, shape),
    }
    .map_err(|e| SceneError::MeshEdit(e.to_string()))?;
    // Extrude and inset report the moved / inner faces; the bevel shrinks the faces in place.
    let kept = match op {
        MeshOp::Bevel => ids.iter().map(|f| f.index() as u32).collect(),
        _ => result.faces.iter().map(|f| f.index() as u32).collect(),
    };
    Ok(MeshEdit {
        mesh: SharedMesh::new(result.mesh),
        faces: kept,
    })
}

/// [`edit_faces`] on a single face.
pub fn edit_face(
    scene: &Scene,
    node: NodeId,
    face: u32,
    op: MeshOp,
    amount: f64,
) -> Result<MeshEdit, SceneError> {
    edit_faces(scene, node, &[face], op, amount, RegionMode::Individual)
}

/// The mesh of node `node` with the vertices of `faces` moved by `delta` (a transform in the
/// node's local space). Neighbouring faces follow because they share those vertices. The scene is
/// not modified: the result is either shown as a live preview or installed with `SetMesh`.
pub fn transform_faces(
    scene: &Scene,
    node: NodeId,
    faces: &[u32],
    delta: DMat4,
) -> Result<SharedMesh, SceneError> {
    let (mesh, ids) = selected_faces(scene, node, faces)?;
    let moved = mesh
        .with_moved_vertices(&unique_vertices(mesh, &ids), |p| delta.transform_point3(p))
        .map_err(|e| SceneError::MeshEdit(e.to_string()))?;
    Ok(SharedMesh::new(moved))
}

/// [`transform_faces`] on a single face.
pub fn transform_face(
    scene: &Scene,
    node: NodeId,
    face: u32,
    delta: DMat4,
) -> Result<SharedMesh, SceneError> {
    transform_faces(scene, node, &[face], delta)
}

/// The vertices of `faces`, each once, in index order (a vertex shared by two faces moves once).
pub(crate) fn unique_vertices(
    mesh: &HalfEdgeMesh,
    faces: &[FaceId],
) -> Vec<space3d_mesh::VertexId> {
    let set: BTreeSet<_> = faces.iter().flat_map(|&f| mesh.face_vertices(f)).collect();
    set.into_iter().collect()
}

/// Average of the vertices of `faces` (each counted once): the pivot of a gizmo that moves them.
/// `None` when the node has no base mesh, the selection is empty or a face does not exist.
pub fn faces_centroid(scene: &Scene, node: NodeId, faces: &[u32]) -> Option<DVec3> {
    let (mesh, ids) = selected_faces(scene, node, faces).ok()?;
    let vertices = unique_vertices(mesh, &ids);
    Some(vertices.iter().map(|&v| mesh.position(v)).sum::<DVec3>() / vertices.len() as f64)
}

/// Result of [`scatter_greebles`].
#[derive(Debug, Clone, PartialEq)]
pub struct GreebleEdit {
    /// The mesh with its parts, ready for [`SetMesh`](crate::SetMesh).
    pub mesh: SharedMesh,
    /// How many parts were placed.
    pub parts: usize,
}

/// Scatters kitbash parts on `face` of mesh node `node` (on every face when `face` is `None`).
/// The scene is not modified. The original faces keep their indices, so the face selection and
/// per-face materials stay valid.
pub fn scatter_greebles(
    scene: &Scene,
    node: NodeId,
    face: Option<u32>,
    params: &ScatterParams,
) -> Result<GreebleEdit, SceneError> {
    match face {
        Some(face) => scatter_greebles_on(scene, node, &[face], params),
        None => scatter_greebles_on(scene, node, &[], params),
    }
}

/// [`scatter_greebles`] on several faces at once; an empty `faces` means every face. A face listed
/// twice counts once and a face that does not exist is an error (both checked by the generator).
pub fn scatter_greebles_on(
    scene: &Scene,
    node: NodeId,
    faces: &[u32],
    params: &ScatterParams,
) -> Result<GreebleEdit, SceneError> {
    let mesh = scene
        .node(node)
        .ok_or(SceneError::NotFound(node))?
        .base_mesh()
        .ok_or(SceneError::NotAMesh(node))?;
    let faces: Vec<usize> = if faces.is_empty() {
        (0..mesh.face_count()).collect()
    } else {
        faces.iter().map(|&f| f as usize).collect()
    };
    let out = scatter(mesh, &faces, params).map_err(|e| SceneError::Generation(e.to_string()))?;
    Ok(GreebleEdit {
        mesh: SharedMesh::new(out.mesh),
        parts: out.parts,
    })
}
