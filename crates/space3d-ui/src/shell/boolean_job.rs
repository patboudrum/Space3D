//! Booleans run off the interface thread (ADR-0140): a worker computes the result from a snapshot
//! of the objects (the target and one or several tools, ADR-0148) while a progress window with a "Cancel" button shows how far it is. The
//! scene is only touched when the result arrives, as one undo step, and only if the objects
//! are still what the worker read.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use egui::{Key, Modifiers, ProgressBar};
use space3d_core::{
    BooleanControl, BooleanError, BooleanJob, BooleanNodes, BooleanOp, BooleanRefusal, MeshError,
    NodeId, SceneError, SharedMesh,
};

use super::Shell;
use super::file_util::dialog_window;
use crate::strings;

/// How often the window is redrawn while a boolean runs.
const REFRESH: Duration = Duration::from_millis(50);

/// A boolean being computed.
pub(super) struct Run {
    pub(super) target: NodeId,
    pub(super) tools: Vec<NodeId>,
    pub(super) op: BooleanOp,
    pub(super) job: BooleanJob,
    pub(super) keep_tool: bool,
    /// Show the result instead of applying it (`boolean_preview`).
    preview: bool,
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

    /// Starts `target op tools...` on a worker thread. The scene is not modified until it
    /// finishes. A preview of the same choice that is still valid is applied as it is, without
    /// computing.
    pub(super) fn start_boolean(
        &mut self,
        target: NodeId,
        tools: Vec<NodeId>,
        op: BooleanOp,
        keep_tool: bool,
    ) -> Result<(), SceneError> {
        if let Some(held) = self.take_boolean_preview(target, &tools, op, keep_tool) {
            return self.commit_boolean(target, tools, held.job, held.mesh, keep_tool);
        }
        // A preview of something else is of no use any more (and would hide the result).
        self.clear_boolean_preview();
        self.start_boolean_with(target, tools, op, keep_tool, |job, control| {
            job.run(Some(control))
        })
    }

    /// [`Self::start_boolean`] with the computation given, so that tests can hold the worker back.
    pub(super) fn start_boolean_with<F>(
        &mut self,
        target: NodeId,
        tools: Vec<NodeId>,
        op: BooleanOp,
        keep_tool: bool,
        work: F,
    ) -> Result<(), SceneError>
    where
        F: FnOnce(&BooleanJob, &BooleanControl) -> Result<SharedMesh, MeshError> + Send + 'static,
    {
        self.spawn_boolean(target, tools, op, keep_tool, false, work)
    }

    /// Runs the computation on a worker; `preview` tells what to do with the result.
    pub(super) fn spawn_boolean<F>(
        &mut self,
        target: NodeId,
        tools: Vec<NodeId>,
        op: BooleanOp,
        keep_tool: bool,
        preview: bool,
        work: F,
    ) -> Result<(), SceneError>
    where
        F: FnOnce(&BooleanJob, &BooleanControl) -> Result<SharedMesh, MeshError> + Send + 'static,
    {
        if self.boolean_run.is_some() {
            return Err(SceneError::Boolean(BooleanRefusal::Busy));
        }
        let job = BooleanJob::with_tools(&self.scene, target, &tools, op)?;
        let control = BooleanControl::new();
        let (sender, receiver) = mpsc::channel();
        let (worker_job, worker_control) = (job.clone(), control.clone());
        std::thread::Builder::new()
            .name("boolean".into())
            .spawn(move || {
                // The receiver is gone when the user cancelled: nobody to tell.
                let _ = sender.send(work(&worker_job, &worker_control));
            })
            .map_err(|e| {
                SceneError::Mesh(MeshError::Boolean(BooleanError::Engine(e.to_string())))
            })?;
        self.boolean_run = Some(Run {
            target,
            tools,
            op,
            job,
            keep_tool,
            preview,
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
            Err(TryRecvError::Disconnected) => Err(space3d_core::BooleanError::Engine(
                "the worker stopped unexpectedly".into(),
            )
            .into()),
        };
        let Some(run) = self.boolean_run.take() else {
            return;
        };
        match outcome {
            Ok(mesh) if run.preview => {
                self.hold_boolean_preview(run, mesh);
            }
            Ok(mesh) => {
                let result =
                    self.commit_boolean(run.target, run.tools, run.job, mesh, run.keep_tool);
                self.finish_edit(result);
            }
            Err(MeshError::Cancelled) => self.boolean_cancelled(),
            Err(err) => self.finish_edit(Err(SceneError::Mesh(err))),
        }
    }

    /// Records `target op tools...` as one undo step, from a result computed beforehand.
    fn commit_boolean(
        &mut self,
        target: NodeId,
        tools: Vec<NodeId>,
        job: BooleanJob,
        mesh: SharedMesh,
        keep_tool: bool,
    ) -> Result<(), SceneError> {
        let command =
            BooleanNodes::many_with_result(target, tools, job, mesh).keeping_tool(keep_tool);
        let result = self.history.execute(&mut self.scene, command);
        if result.is_ok() {
            // The face indices of the result are unrelated to the old ones.
            self.selection = Some(target);
            self.faces.clear();
            self.elements.clear();
        }
        result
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
