//! The small state transitions around an edit: dropping previews, reporting a failed edit,
//! keeping the selection valid, and the selection / camera accessors.

use space3d_core::SceneError;

use super::Shell;
use crate::strings;
use crate::viewport::ViewportView;

impl Shell {
    /// Drops the live previews (gizmo drags of an object or a face, material edit).
    pub(super) fn clear_previews(&mut self) {
        self.preview = None;
        self.face_preview = None;
        self.modifier_preview = None;
        self.material_preview = None;
        self.world_preview = None;
        self.planet_preview = None;
        self.star_preview = None;
        self.light_preview = None;
        self.volume_preview = None;
        self.lens_preview = None;
        self.fog_preview = None;
        self.shadow_preview = None;
        self.ao_preview = None;
        self.post_preview = None;
    }

    /// Reports a failed edit (log + status bar) and drops a selection that no longer exists.
    pub(super) fn finish_edit(&mut self, result: Result<(), SceneError>) {
        self.notice = None;
        match result {
            Ok(()) => self.edit_error = None,
            Err(err) => {
                tracing::error!("scene edit failed: {err}");
                self.edit_error = Some(strings::scene_edit_failed(&err));
            }
        }
        if self.selection.is_some_and(|id| !self.scene.contains(id)) {
            self.selection = None;
        }
        if self.selection.is_none() {
            self.faces.clear();
        }
        // Edges and vertices only mean something on the mesh they were picked on.
        match self
            .selection
            .and_then(|id| self.scene.node(id)?.base_mesh())
        {
            Some(mesh) if self.elements.node == self.selection => {
                self.elements.retain_existing(mesh);
            }
            _ => self.elements.clear(),
        }
    }

    /// Selected node, if any.
    pub fn selection(&self) -> Option<space3d_core::NodeId> {
        self.selection
    }

    /// Tells the shell where the 3D camera is (needed for picking and gizmos).
    /// Returns `true` if it moved, so the caller can schedule a redraw of the overlays.
    pub fn set_viewport_view(&mut self, view: ViewportView) -> bool {
        let changed = self.view != Some(view);
        self.view = Some(view);
        changed
    }
}
