//! Preview of a boolean before applying it (ADR-0142): the result is computed on the worker of
//! `boolean_job`, then shown in the viewport in place of the target (and without the second object
//! unless kept) while the scene is left alone. "Apply" with the same choice records that very
//! result without computing it again; anything that changes what it was computed from drops it.

use space3d_core::{BooleanJob, BooleanOp, NodeId, SceneError, SharedMesh};

use super::Shell;
use super::boolean_job::Run;
use crate::scene_objects::SceneObject;
use crate::strings;

/// A computed result held for display, and what it was computed from.
pub(super) struct Preview {
    pub(super) target: NodeId,
    pub(super) tool: NodeId,
    pub(super) op: BooleanOp,
    pub(super) keep_tool: bool,
    pub(super) job: BooleanJob,
    pub(super) mesh: SharedMesh,
}

impl Preview {
    /// `true` while the scene still gives the objects the same inputs, and the target is selected.
    fn is_valid(&self, shell: &Shell) -> bool {
        shell.selection == Some(self.target)
            && BooleanJob::new(&shell.scene, self.target, self.tool, self.op)
                .is_ok_and(|now| now.same_inputs(&self.job))
    }
}

impl Shell {
    /// Starts computing `target op tool` for display. The scene is not modified.
    pub(super) fn start_boolean_preview(
        &mut self,
        target: NodeId,
        tool: NodeId,
        op: BooleanOp,
        keep_tool: bool,
    ) -> Result<(), SceneError> {
        self.spawn_boolean(target, tool, op, keep_tool, true, |job, control| {
            job.run(Some(control))
        })
    }

    /// Keeps the result of a finished preview run for display.
    pub(super) fn hold_boolean_preview(&mut self, run: Run, mesh: SharedMesh) {
        self.edit_error = None;
        self.notice = Some(strings::boolean_preview_ready());
        self.boolean_preview = Some(Preview {
            target: run.target,
            tool: run.tool,
            op: run.op,
            keep_tool: run.keep_tool,
            job: run.job,
            mesh,
        });
    }

    /// Drops the preview, if any.
    pub(super) fn clear_boolean_preview(&mut self) {
        self.boolean_preview = None;
    }

    /// Takes the preview if it is the one of this choice and still valid.
    pub(super) fn take_boolean_preview(
        &mut self,
        target: NodeId,
        tool: NodeId,
        op: BooleanOp,
        keep_tool: bool,
    ) -> Option<Preview> {
        let held = self.boolean_preview.take()?;
        let same =
            (held.target, held.tool, held.op, held.keep_tool) == (target, tool, op, keep_tool);
        (same && held.is_valid(self)).then_some(held)
    }

    /// Drops the preview when it no longer matches the scene (an object moved or was edited,
    /// deleted, another object got selected...).
    pub(super) fn refresh_boolean_preview(&mut self) {
        let stale = self
            .boolean_preview
            .as_ref()
            .is_some_and(|p| !p.is_valid(self));
        if stale {
            self.boolean_preview = None;
            self.notice = Some(strings::boolean_preview_stale());
        }
    }

    /// What the properties panel knows of the preview: the choice it shows.
    pub(super) fn boolean_preview_key(&self) -> Option<(NodeId, NodeId, BooleanOp, bool)> {
        let p = self.boolean_preview.as_ref()?;
        Some((p.target, p.tool, p.op, p.keep_tool))
    }

    /// Shows the previewed result in place of the target, and hides the second object unless kept.
    pub(super) fn show_boolean_preview(&self, objects: &mut Vec<SceneObject>) {
        let Some(preview) = self.boolean_preview.as_ref().filter(|p| p.is_valid(self)) else {
            return;
        };
        if !preview.keep_tool {
            objects.retain(|o| o.node != preview.tool);
        }
        for object in objects.iter_mut().filter(|o| o.node == preview.target) {
            object.mesh = preview.mesh.clone();
            // The selected faces and the painted ones belong to the mesh being replaced.
            object.faces = std::sync::Arc::from([]);
            object.mirror_faces = std::sync::Arc::from([]);
            object.face_materials = None;
        }
    }
}
