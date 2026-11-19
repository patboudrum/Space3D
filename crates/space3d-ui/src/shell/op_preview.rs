//! Live preview of a mesh operator while its value is dragged: the result is computed on a copy
//! and shown in place of the node's mesh; nothing is recorded.

use space3d_core::{
    SceneError, SharedMesh, bevel_selected_edges, bevel_selected_vertices, edit_faces_shaped,
    mirrored_faces,
};

use super::Shell;
use super::element_edit::{mirrored_edges, mirrored_vertices};
use crate::outliner::EditRequest;

impl Shell {
    /// Shows what `request` (a face operator, an edge bevel or a vertex bevel) would give. Any
    /// other request, or one that fails (a width too large, say), leaves no preview: the user is
    /// still dragging, so a failure is not worth an error message.
    pub(super) fn preview_op(&mut self, request: EditRequest) {
        let axis = self.viewport.model_symmetry();
        let scene = &self.scene;
        let shown: Result<Option<(space3d_core::NodeId, SharedMesh)>, SceneError> = match request {
            EditRequest::MeshOp {
                node,
                faces,
                op,
                amount,
                mode,
                shape,
            } => mirrored_faces(scene, node, &faces, axis)
                .and_then(|faces| edit_faces_shaped(scene, node, &faces, op, amount, mode, shape))
                .map(|edit| Some((node, edit.mesh))),
            EditRequest::BevelEdges {
                node,
                edges,
                amount,
                shape,
            } => mirrored_edges(scene, node, &edges, axis)
                .and_then(|edges| bevel_selected_edges(scene, node, &edges, amount, shape))
                .map(|mesh| Some((node, mesh))),
            EditRequest::BevelVertices {
                node,
                vertices,
                amount,
                shape,
            } => mirrored_vertices(scene, node, &vertices, axis)
                .and_then(|vertices| bevel_selected_vertices(scene, node, &vertices, amount, shape))
                .map(|mesh| Some((node, mesh))),
            _ => Ok(None),
        };
        self.face_preview = shown.unwrap_or_else(|err| {
            tracing::debug!("operator preview failed: {err}");
            None
        });
    }
}
