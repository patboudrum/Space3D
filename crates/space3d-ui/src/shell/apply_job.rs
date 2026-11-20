//! "Apply" the modifier stack off the interface thread (ADR-0146). A stack that holds an enabled
//! boolean can take long to bake: a worker computes it from a snapshot while a progress window
//! with a "Cancel" button shows how far it is, and the scene is only touched when the result
//! arrives, as one undo step, and only if it still holds what the worker read. A stack without
//! a boolean is baked at once, as before.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use egui::{Key, Modifiers, ProgressBar};
use space3d_core::{
    ApplyModifiers, BooleanControl, BooleanError, BooleanRefusal, Evaluation, MeshError, NodeId,
    SceneError, StackJob,
};

use super::Shell;
use super::file_util::dialog_window;
use crate::strings;

/// How often the window is redrawn while a worker runs.
const REFRESH: Duration = Duration::from_millis(50);

/// A stack being baked.
pub(super) struct Run {
    job: StackJob,
    control: BooleanControl,
    receiver: Receiver<Result<Evaluation, MeshError>>,
}

impl Shell {
    /// `true` while a stack is being baked by a worker.
    pub fn apply_running(&self) -> bool {
        self.apply_run.is_some()
    }

    /// Starts baking the stack of `node` on a worker when an enabled boolean makes that slow.
    /// `Ok(false)`: nothing was started, the caller bakes it directly.
    pub(super) fn start_apply(&mut self, node: NodeId) -> Result<bool, SceneError> {
        self.start_apply_with(node, |job, control| job.run(Some(control)))
    }

    /// [`Self::start_apply`] with the computation given, so that tests can hold the worker back.
    pub(super) fn start_apply_with<F>(&mut self, node: NodeId, work: F) -> Result<bool, SceneError>
    where
        F: FnOnce(&StackJob, &BooleanControl) -> Result<Evaluation, MeshError> + Send + 'static,
    {
        if !self.scene.deferred_booleans() {
            return Ok(false);
        }
        let Some(job) = self.scene.apply_stack_job(node) else {
            return Ok(false);
        };
        if self.boolean_run.is_some() || self.apply_run.is_some() {
            return Err(SceneError::Boolean(BooleanRefusal::Busy));
        }
        // A tool still waiting for its own worker would be read out of date.
        if !self.scene.stack_settled(node) {
            return Err(SceneError::Boolean(BooleanRefusal::Waiting));
        }
        let control = BooleanControl::new();
        let (sender, receiver) = mpsc::channel();
        let (worker_job, worker_control) = (job.clone(), control.clone());
        std::thread::Builder::new()
            .name("apply-modifiers".into())
            .spawn(move || {
                // The receiver is gone when the user cancelled: nobody to tell.
                let _ = sender.send(work(&worker_job, &worker_control));
            })
            .map_err(|e| {
                SceneError::Mesh(MeshError::Boolean(BooleanError::Engine(e.to_string())))
            })?;
        self.apply_run = Some(Run {
            job,
            control,
            receiver,
        });
        Ok(true)
    }

    /// Stops the bake in progress, if any (the project was replaced, the user cancelled).
    pub(super) fn cancel_apply(&mut self) {
        if let Some(run) = self.apply_run.take() {
            run.control.cancel();
        }
    }

    /// Takes the result if the worker is done and records it. Never waits.
    pub(super) fn poll_apply(&mut self, ctx: &egui::Context) {
        let Some(run) = &self.apply_run else {
            return;
        };
        let outcome = match run.receiver.try_recv() {
            Ok(outcome) => outcome,
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(REFRESH);
                return;
            }
            Err(TryRecvError::Disconnected) => Err(space3d_core::BooleanError::Engine(
                "the worker stopped unexpectedly".into(),
            )
            .into()),
        };
        let Some(run) = self.apply_run.take() else {
            return;
        };
        match outcome {
            Ok(evaluation) => {
                let node = run.job.node();
                let command = ApplyModifiers::with_result(run.job, evaluation);
                let result = self.history.execute(&mut self.scene, command);
                if result.is_ok() && self.selection == Some(node) {
                    // The faces of the baked mesh are not the faces that were selected.
                    self.faces.clear();
                    self.elements.clear();
                }
                self.finish_edit(result);
            }
            Err(MeshError::Cancelled) => self.apply_cancelled(),
            Err(err) => self.finish_edit(Err(SceneError::Mesh(err))),
        }
    }

    fn apply_cancelled(&mut self) {
        self.edit_error = None;
        self.notice = Some(strings::apply_cancelled());
    }

    /// Draws the progress window while a stack is baked; "Cancel" or Escape stops it.
    pub(super) fn show_apply_run(&mut self, ctx: &egui::Context) {
        let Some(run) = &self.apply_run else {
            return;
        };
        let progress = run.control.progress();
        let mut cancel = false;
        dialog_window(&strings::apply_title()).show(ctx, |ui| {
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
            self.cancel_apply();
            self.apply_cancelled();
        }
    }
}
