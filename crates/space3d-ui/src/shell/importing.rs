//! Importing a model off the interface thread (ADR-0161). The application reads and parses the
//! glTF / OBJ on a worker (`space3d-io`) and hands the shell the channel the result comes
//! through; meanwhile a modal window says what is being read and can be cancelled, and the scene
//! cannot be edited. Nothing changes until the model arrives (then it is added as one undo step,
//! see `Shell::model_imported`); cancelling drops the result.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use egui::{Key, Modifiers, ProgressBar};
use space3d_io::{ImportedModel, ModelIoError};

use super::Shell;
use super::file_failure::FileFailure;
use super::files::FileOp;
use crate::strings;

/// How often the window is redrawn while the file is read.
const REFRESH: Duration = Duration::from_millis(50);

/// What the worker answers: the model, or the reason it could not be read.
pub type ImportOutcome = Result<ImportedModel, ModelIoError>;

/// A model being read.
pub(super) struct Importing {
    path: PathBuf,
    receiver: Receiver<ImportOutcome>,
}

impl Shell {
    /// The model at `path` is being read by a worker that answers through `receiver`. It is added
    /// to the scene when it arrives.
    pub fn model_loading(&mut self, path: PathBuf, receiver: Receiver<ImportOutcome>) {
        self.importing = Some(Importing { path, receiver });
    }

    /// `true` while a model is being read.
    pub fn importing_model(&self) -> bool {
        self.importing.is_some()
    }

    /// Takes the model if the worker is done and adds it. Never waits.
    pub(super) fn poll_importing(&mut self, ctx: &egui::Context) {
        let Some(importing) = &self.importing else {
            return;
        };
        let outcome = match importing.receiver.try_recv() {
            Ok(outcome) => outcome.map_err(FileFailure::from),
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(REFRESH);
                return;
            }
            Err(TryRecvError::Disconnected) => Err(FileFailure::WorkerStopped),
        };
        let Some(importing) = self.importing.take() else {
            return;
        };
        match outcome {
            Ok(model) => self.model_imported(model, &importing.path),
            Err(error) => self.file_failed(FileOp::Import, error),
        }
    }

    /// Draws the modal window while a model is read; "Cancel" or Escape drops the result.
    pub(super) fn show_importing(&mut self, ctx: &egui::Context) {
        let Some(importing) = &self.importing else {
            return;
        };
        let name = importing
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut cancel = false;
        egui::Modal::new(egui::Id::new("importing_model")).show(ctx, |ui| {
            ui.heading(strings::importing_title());
            ui.label(strings::importing_progress(&name));
            ui.add(ProgressBar::new(0.0).desired_width(320.0).animate(true));
            cancel = ui.button(strings::button_cancel()).clicked();
        });
        if cancel || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.importing = None;
            self.edit_error = None;
            self.notice = Some(strings::importing_cancelled());
        }
    }
}

#[cfg(test)]
#[path = "importing_tests.rs"]
mod tests;
