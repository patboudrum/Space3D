//! Booleans run off the interface thread (ADR-0140): a worker computes the result from a snapshot
//! of the two objects while a progress window with a "Cancel" button shows how far it is. The
//! scene is only touched when the result arrives, as one undo step, and only if the two objects
//! are still what the worker read.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use egui::{Key, Modifiers, ProgressBar};
use space3d_core::{
    BooleanControl, BooleanJob, BooleanNodes, BooleanOp, MeshError, NodeId, SceneError, SharedMesh,
};

use super::Shell;
use super::file_util::dialog_window;
use crate::strings;

/// How often the window is redrawn while a boolean runs.
const REFRESH: Duration = Duration::from_millis(50);

/// A boolean being computed.
pub(super) struct Run {
    target: NodeId,
    tool: NodeId,
    job: BooleanJob,
    keep_tool: bool,
    control: BooleanControl,
    receiver: Receiver<Result<SharedMesh, MeshError>>,
}

impl Run {
    /// Asks the worker to stop; nobody waits for it.
    fn cancel(&self) {
        self.control.cancel();
    }
}

impl Shell {
    /// `true` while a boolean is being computed.
    pub fn boolean_running(&self) -> bool {
        self.boolean_run.is_some()
    }

    /// Starts `target op tool` on a worker thread. The scene is not modified until it finishes.
    pub(super) fn start_boolean(
        &mut self,
        target: NodeId,
        tool: NodeId,
        op: BooleanOp,
        keep_tool: bool,
    ) -> Result<(), SceneError> {
        self.start_boolean_with(target, tool, op, keep_tool, |job, control| {
            job.run(Some(control))
        })
    }

    /// [`Self::start_boolean`] with the computation given, so that tests can hold the worker back.
    pub(super) fn start_boolean_with<F>(
        &mut self,
        target: NodeId,
        tool: NodeId,
        op: BooleanOp,
        keep_tool: bool,
        work: F,
    ) -> Result<(), SceneError>
    where
        F: FnOnce(&BooleanJob, &BooleanControl) -> Result<SharedMesh, MeshError> + Send + 'static,
    {
        if self.boolean_run.is_some() {
            return Err(SceneError::MeshEdit(strings::boolean_busy()));
        }
        let job = BooleanJob::new(&self.scene, target, tool, op)?;
        let control = BooleanControl::new();
        let (sender, receiver) = mpsc::channel();
        let (worker_job, worker_control) = (job.clone(), control.clone());
        std::thread::Builder::new()
            .name("boolean".into())
            .spawn(move || {
                // The receiver is gone when the user cancelled: nobody to tell.
                let _ = sender.send(work(&worker_job, &worker_control));
            })
            .map_err(|e| SceneError::MeshEdit(e.to_string()))?;
        self.boolean_run = Some(Run {
            target,
            tool,
            job,
            keep_tool,
            control,
            receiver,
        });
        Ok(())
    }

    /// Stops the boolean in progress, if any (the project was replaced, the user cancelled).
    pub(super) fn cancel_boolean(&mut self) {
        if let Some(run) = self.boolean_run.take() {
            run.cancel();
        }
    }

    /// Takes the result of the boolean if the worker is done and applies it. Never waits.
    pub(super) fn poll_boolean(&mut self, ctx: &egui::Context) {
        let Some(run) = &self.boolean_run else {
            return;
        };
        let outcome = match run.receiver.try_recv() {
            Ok(outcome) => outcome,
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(REFRESH);
                return;
            }
            Err(TryRecvError::Disconnected) => Err(MeshError::Corrupt(
                "the boolean worker stopped unexpectedly".into(),
            )),
        };
        let Some(run) = self.boolean_run.take() else {
            return;
        };
        match outcome {
            Ok(mesh) => {
                let command = BooleanNodes::with_result(run.target, run.tool, run.job, mesh)
                    .keeping_tool(run.keep_tool);
                let result = self.history.execute(&mut self.scene, command);
                if result.is_ok() {
                    // The face indices of the result are unrelated to the old ones.
                    self.selection = Some(run.target);
                    self.faces.clear();
                    self.elements.clear();
                }
                self.finish_edit(result);
            }
            Err(MeshError::Cancelled) => self.boolean_cancelled(),
            Err(err) => self.finish_edit(Err(SceneError::MeshEdit(err.to_string()))),
        }
    }

    fn boolean_cancelled(&mut self) {
        self.edit_error = None;
        self.notice = Some(strings::boolean_cancelled());
    }

    /// Draws the progress window while a boolean runs; "Cancel" or Escape stops it.
    pub(super) fn show_boolean_run(&mut self, ctx: &egui::Context) {
        let Some(run) = &self.boolean_run else {
            return;
        };
        let progress = run.control.progress();
        let mut cancel = false;
        dialog_window(&strings::boolean_title()).show(ctx, |ui| {
            let percent = (progress * 100.0).clamp(0.0, 100.0);
            ui.label(strings::boolean_progress(percent as u32));
            ui.add(
                ProgressBar::new(progress.clamp(0.0, 1.0))
                    .desired_width(320.0)
                    .animate(true),
            );
            cancel = ui.button(strings::button_cancel()).clicked();
        });
        if cancel || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.cancel_boolean();
            self.boolean_cancelled();
        }
    }
}
