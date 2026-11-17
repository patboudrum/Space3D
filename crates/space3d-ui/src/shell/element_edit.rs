//! Applying the edge and vertex requests of the editor: selection, gizmo drags, edge bevel.

use space3d_core::{
    SceneError, SetMesh, bevel_selected_edges, bevel_selected_vertices, transform_elements,
};

use super::Shell;
use crate::outliner::EditRequest;

impl Shell {
    /// Applies a request about edges or vertices. `None` for a selection change or a live preview
    /// (nothing recorded, nothing to report), otherwise the result of the undo-able command.
    pub(super) fn apply_element(&mut self, request: EditRequest) -> Option<Result<(), SceneError>> {
        let scene = &mut self.scene;
        Some(match request {
            EditRequest::SelectElement(node, element) => {
                self.selection = Some(node);
                self.faces.clear();
                self.elements.set(node, element);
                return None;
            }
            EditRequest::ToggleElement(node, element) => {
                self.selection = Some(node);
                self.faces.clear();
                self.elements.toggle(node, element);
                return None;
            }
            EditRequest::PreviewElements {
                node,
                elements,
                delta,
            } => {
                match transform_elements(scene, node, &elements, delta) {
                    Ok(mesh) => self.face_preview = Some((node, mesh)),
                    Err(err) => {
                        tracing::error!("element preview failed: {err}");
                        self.face_preview = None;
                    }
                }
                return None;
            }
            EditRequest::CommitElements {
                node,
                elements,
                delta,
            } => {
                self.face_preview = None;
                // The topology is unchanged: the selection stays.
                transform_elements(scene, node, &elements, delta)
                    .and_then(|mesh| self.history.execute(scene, SetMesh::new(node, mesh)))
            }
            EditRequest::BevelEdges {
                node,
                edges,
                amount,
                shape,
            } => {
                self.face_preview = None;
                let result = bevel_selected_edges(scene, node, &edges, amount, shape)
                    .and_then(|mesh| self.history.execute(scene, SetMesh::new(node, mesh)));
                if result.is_ok() {
                    // The vertices of the new mesh are unrelated to the old ones.
                    self.elements.clear();
                }
                result
            }
            EditRequest::BevelVertices {
                node,
                vertices,
                amount,
                shape,
            } => {
                self.face_preview = None;
                let result = bevel_selected_vertices(scene, node, &vertices, amount, shape)
                    .and_then(|mesh| self.history.execute(scene, SetMesh::new(node, mesh)));
                if result.is_ok() {
                    self.elements.clear();
                }
                result
            }
            _ => return None,
        })
    }
}
