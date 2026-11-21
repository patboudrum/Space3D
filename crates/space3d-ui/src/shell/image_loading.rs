//! Adding a picture to the image library from a file, off the interface thread.
//!
//! "Add…" in the material editor asks for a PNG file (system picker, else the path window);
//! a worker reads and decodes it (`space3d-io`), and when it arrives it is added to the library
//! and made the base map of the material that asked, as one undo step. A failure goes to the
//! status bar and the log; nothing changes.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use space3d_core::{AddImage, MaterialId, SceneImage};
use space3d_io::{ImageIoError, read_scene_image};

use super::Shell;
use super::file_failure::FileFailure;
use super::files::{FileOp, PathMode};

/// How often the interface looks for the answer while a file is read.
const REFRESH: Duration = Duration::from_millis(50);

/// A picture being read.
pub(super) struct ImageLoading {
    material: MaterialId,
    receiver: Receiver<Result<SceneImage, ImageIoError>>,
}

impl Shell {
    /// Asks the user for a picture that will become the base map of `material`.
    pub(super) fn ask_for_image(&mut self, material: MaterialId) {
        if self.image_loading.is_some() || self.picking_file() {
            return;
        }
        self.image_for = Some(material);
        self.open_path_dialog(PathMode::Image);
    }

    /// Starts reading the picture at `path` for the material that asked for it.
    pub(super) fn load_image(&mut self, path: PathBuf) {
        let Some(material) = self.image_for.take() else {
            return;
        };
        let (sender, receiver) = mpsc::channel();
        let worker = std::thread::Builder::new()
            .name("load-image".into())
            .spawn(move || {
                let _ = sender.send(read_scene_image(&path));
            });
        match worker {
            Ok(_) => self.image_loading = Some(ImageLoading { material, receiver }),
            Err(source) => self.file_failed(FileOp::Image, FileFailure::WorkerStart(source)),
        }
    }

    /// `true` while a picture is being read.
    pub fn loading_image(&self) -> bool {
        self.image_loading.is_some()
    }

    /// Takes the picture if the worker is done and adds it. Never waits.
    pub(super) fn poll_image_loading(&mut self, ctx: &egui::Context) {
        let Some(loading) = &self.image_loading else {
            return;
        };
        let outcome = match loading.receiver.try_recv() {
            Ok(outcome) => outcome.map_err(FileFailure::from),
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(REFRESH);
                return;
            }
            Err(TryRecvError::Disconnected) => Err(FileFailure::WorkerStopped),
        };
        let Some(loading) = self.image_loading.take() else {
            return;
        };
        let added = outcome.and_then(|image| {
            let id = self.scene.allocate_image_id();
            let command = AddImage::new(id, image).used_by(loading.material);
            self.history
                .execute(&mut self.scene, command)
                .map_err(FileFailure::from)
        });
        match added {
            Ok(()) => self.files.mark_dirty(),
            Err(error) => self.file_failed(FileOp::Image, error),
        }
    }
}
