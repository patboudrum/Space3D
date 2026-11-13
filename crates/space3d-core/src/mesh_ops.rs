//! Mesh operators applied to a scene node's selected face.
//!
//! The editor selects one face at a time; this turns "extrude / inset / bevel the selected face"
//! into a new [`SharedMesh`] that a [`SetMesh`](crate::SetMesh) command can install.

use glam::DMat4;
use space3d_gen::{ScatterParams, scatter};
use space3d_mesh::{FaceId, RegionMode, bevel_edges, extrude_faces, inset_faces};

use crate::scene::{NodeId, Scene, SceneError};
use crate::shared_mesh::SharedMesh;

/// An operator that edits the selected face.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MeshOp {
    /// Push the face out (or in, if negative) along its normal, with walls.
    Extrude,
    /// Shrink the face inside its border, with a ring of quads around it.
    Inset,
    /// Chamfer every edge of the face.
    Bevel,
}

/// Result of [`edit_face`].
#[derive(Debug, Clone, PartialEq)]
pub struct MeshEdit {
    /// The edited mesh, ready for [`SetMesh`](crate::SetMesh).
    pub mesh: SharedMesh,
    /// Face to keep selected (the moved, inner or shrunk face).
    pub face: u32,
}

/// Applies `op` with the given `amount` (distance, thickness or width, in local units) to `face`
/// of mesh node `node`. The scene is not modified.
pub fn edit_face(
    scene: &Scene,
    node: NodeId,
    face: u32,
    op: MeshOp,
    amount: f64,
) -> Result<MeshEdit, SceneError> {
    let mesh = scene
        .node(node)
        .ok_or(SceneError::NotFound(node))?
        .base_mesh()
        .ok_or(SceneError::NotAMesh(node))?;
    let face = FaceId::from_index(face as usize);
    if face.index() >= mesh.face_count() {
        return Err(SceneError::MeshEdit(
            "the selected face does not exist".into(),
        ));
    }
    let result = match op {
        MeshOp::Extrude => extrude_faces(mesh, &[face], amount, RegionMode::Region),
        MeshOp::Inset => inset_faces(mesh, &[face], amount, RegionMode::Individual),
        MeshOp::Bevel => bevel_edges(mesh, &mesh.face_halfedges(face), amount),
    }
    .map_err(|e| SceneError::MeshEdit(e.to_string()))?;
    // Extrude and inset keep the face index and bevel shrinks the face in place.
    Ok(MeshEdit {
        mesh: SharedMesh::new(result.mesh),
        face: face.index() as u32,
    })
}

/// The mesh of node `node` with the vertices of `face` moved by `delta` (a transform in the
/// node's local space). Neighbouring faces follow because they share those vertices. The scene is
/// not modified: the result is either shown as a live preview or installed with `SetMesh`.
pub fn transform_face(
    scene: &Scene,
    node: NodeId,
    face: u32,
    delta: DMat4,
) -> Result<SharedMesh, SceneError> {
    let mesh = scene
        .node(node)
        .ok_or(SceneError::NotFound(node))?
        .base_mesh()
        .ok_or(SceneError::NotAMesh(node))?;
    let face = FaceId::from_index(face as usize);
    if face.index() >= mesh.face_count() {
        return Err(SceneError::MeshEdit(
            "the selected face does not exist".into(),
        ));
    }
    let moved = mesh
        .with_moved_vertices(&mesh.face_vertices(face), |p| delta.transform_point3(p))
        .map_err(|e| SceneError::MeshEdit(e.to_string()))?;
    Ok(SharedMesh::new(moved))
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
    let mesh = scene
        .node(node)
        .ok_or(SceneError::NotFound(node))?
        .base_mesh()
        .ok_or(SceneError::NotAMesh(node))?;
    let faces: Vec<usize> = match face {
        Some(face) => vec![face as usize],
        None => (0..mesh.face_count()).collect(),
    };
    let out = scatter(mesh, &faces, params).map_err(|e| SceneError::Generation(e.to_string()))?;
    Ok(GreebleEdit {
        mesh: SharedMesh::new(out.mesh),
        parts: out.parts,
    })
}
