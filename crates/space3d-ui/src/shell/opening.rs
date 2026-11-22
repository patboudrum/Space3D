//! Opening a project off the interface thread (ADR-0146). The application reads and parses the
//! file on a worker (`space3d-io`, booleans left to the stack workers) and hands the shell the
//! channel the result comes through; meanwhile a modal window says what is being read and can
//! be cancelled. The modal also keeps the user from editing the scene that is about to be
//! replaced. Nothing changes until the scene arrives; cancelling drops the result.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use egui::{Key, Modifiers, ProgressBar};
use space3d_core::Scene;
use space3d_io::ProjectIoError;

use super::Shell;
use super::file_failure::FileFailure;
use super::files::FileOp;
use crate::strings;

/// How often the window is redrawn while the file is read.
const REFRESH: Duration = Duration::from_millis(50);

/// A project being read.
pub(super) struct Opening {
    path: PathBuf,
    /// A user template: the scene is installed as an untitled project, never tied to its file.
    template: bool,
    receiver: Receiver<Result<Scene, ProjectIoError>>,
}

impl Shell {
    /// The project at `path` is being read by a worker that answers through `receiver` (the
    /// scene, or the reason it could not be read). It replaces the project when it arrives.
    pub fn project_loading(
        &mut self,
        path: PathBuf,
        receiver: Receiver<Result<Scene, ProjectIoError>>,
    ) {
        self.opening = Some(Opening {
            path,
            template: false,
            receiver,
        });
    }

    /// Like [`Self::project_loading`] for a user template: the scene replaces the project but
    /// stays untitled, so saving never overwrites the template.
    pub fn template_loading(
        &mut self,
        path: PathBuf,
        receiver: Receiver<Result<Scene, ProjectIoError>>,
    ) {
        self.opening = Some(Opening {
            path,
            template: true,
            receiver,
        });
    }

    /// `true` while a project is being read.
    pub fn opening_project(&self) -> bool {
        self.opening.is_some()
    }

    /// Takes the scene if the worker is done and installs it. Never waits.
    pub(super) fn poll_opening(&mut self, ctx: &egui::Context) {
        let Some(opening) = &self.opening else {
            return;
        };
        let outcome = match opening.receiver.try_recv() {
            Ok(outcome) => outcome.map_err(FileFailure::from),
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(REFRESH);
                return;
            }
            Err(TryRecvError::Disconnected) => Err(FileFailure::WorkerStopped),
        };
        let Some(opening) = self.opening.take() else {
            return;
        };
        match outcome {
            Ok(scene) => self.install(scene, (!opening.template).then_some(opening.path)),
            Err(error) => self.file_failed(FileOp::Open, error),
        }
    }

    /// Draws the modal window while a project is read; "Cancel" or Escape drops the result.
    pub(super) fn show_opening(&mut self, ctx: &egui::Context) {
        let Some(opening) = &self.opening else {
            return;
        };
        let name = opening
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut cancel = false;
        egui::Modal::new(egui::Id::new("opening_project")).show(ctx, |ui| {
            ui.heading(strings::opening_title());
            ui.label(strings::opening_progress(&name));
            ui.add(ProgressBar::new(0.0).desired_width(320.0).animate(true));
            cancel = ui.button(strings::button_cancel()).clicked();
        });
        if cancel || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.opening = None;
            self.edit_error = None;
            self.notice = Some(strings::opening_cancelled());
        }
    }
}
