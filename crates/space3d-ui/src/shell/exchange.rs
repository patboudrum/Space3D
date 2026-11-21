//! Model files in the shell: what happens once the application has read or written a glTF / OBJ.
//!
//! Like the project files, the disk work is done by the application (with `space3d-io`); the
//! shell only receives the result.

use std::path::Path;

use space3d_core::ImportNodes;
use space3d_io::{ExportSummary, ImportedModel};

use super::Shell;
use crate::strings;
use crate::viewport::ViewPose;

impl Shell {
    /// Adds a model read from `path` to the scene as one undo step and selects its first object.
    pub fn model_imported(&mut self, model: ImportedModel, path: &Path) {
        let summary = model.summary;
        let camera = model.camera;
        let (images, base_maps) = (model.images, model.base_maps);
        let command = match ImportNodes::new(&mut self.scene, model.roots, model.materials) {
            Ok(command) => command.with_images(&mut self.scene, images, &base_maps),
            Err(err) => return self.finish_import(Err(err)),
        };
        if command.dropped_images() > 0 {
            tracing::warn!(
                "{} picture(s) of {} left out: the image library is full",
                command.dropped_images(),
                path.display()
            );
        }
        let command = match camera.and_then(|c| c.yfov) {
            Some(yfov) => command.with_yfov(yfov),
            None => command,
        };
        let first = command.first_root();
        let roots = command.roots();
        let result = self.history.execute(&mut self.scene, command);
        if result.is_ok() {
            self.files.mark_dirty();
            self.selection = first;
            let bounds = self.scene.world_bounds(&roots);
            match camera {
                // The file's own point of view wins over looking at the whole model.
                Some(camera) => {
                    self.camera_pose = Some(ViewPose {
                        eye: camera.eye,
                        forward: camera.forward,
                        look_at: bounds.map(|(lo, hi)| (lo + hi) * 0.5),
                    });
                    self.camera_framing = None;
                }
                None => self.camera_framing = bounds,
            }
            self.faces.clear();
            self.clear_previews();
        }
        self.finish_import(result.map(|()| strings::import_done(&summary, path)));
    }

    /// The scene's meshes were written to `path`.
    pub fn model_exported(&mut self, summary: &ExportSummary, path: &Path) {
        self.edit_error = None;
        self.notice = Some(strings::export_done(summary, path));
    }

    fn finish_import(&mut self, result: Result<String, space3d_core::SceneError>) {
        match result {
            Ok(message) => {
                self.edit_error = None;
                self.notice = Some(message);
            }
            Err(err) => {
                tracing::error!("import failed: {err}");
                self.notice = None;
                self.edit_error = Some(strings::import_failed(&err.into()));
            }
        }
    }
}

#[cfg(test)]
#[path = "exchange_tests.rs"]
mod tests;
