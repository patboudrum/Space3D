//! Booleans of modifier stacks run off the interface thread (ADR-0144). The scene (in deferred
//! mode) shows the previous result while a worker computes the next one from a snapshot; the
//! result is installed only if the scene still holds what the worker read. Unlike the one-shot
//! boolean of `boolean_job` nothing modal is shown: the user keeps working, a status bar entry
//! says that a computation is under way, and a worker whose snapshot became obsolete is stopped.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use space3d_core::{BooleanControl, Evaluation, MeshError, StackJob};

use super::Shell;
use super::live_stack::Reuse;
use crate::strings;

/// How often the interface is redrawn while a worker runs.
const REFRESH: Duration = Duration::from_millis(50);

/// A stack being computed.
pub(super) struct Run {
    pub(super) job: StackJob,
    pub(super) control: BooleanControl,
    pub(super) receiver: Receiver<Result<Evaluation, MeshError>>,
}

impl Shell {
    /// `true` while a boolean of a modifier stack is computed or waits for its worker.
    pub fn stack_job_pending(&self) -> bool {
        self.stack_run.is_some() || self.scene.next_stack_job().is_some()
    }

    /// Takes the result of the worker if it is done, then starts the next out-of-date stack.
    /// Never waits.
    pub(super) fn poll_stack_jobs(&mut self, ctx: &egui::Context) {
        self.collect_stack_result();
        if self.stack_run.is_none()
            && let Some(job) = self.scene.next_stack_job()
        {
            // The live preview may already have what this recorded stack needs (ADR-0147).
            match self.reuse_live(&job) {
                Reuse::Installed => ctx.request_repaint(),
                Reuse::Running(run) => self.stack_run = Some(run),
                Reuse::No => {
                    if let Err(err) = self.spawn_stack_job(job) {
                        self.edit_error = Some(err.to_string());
                    }
                }
            }
        }
        if self.stack_run.is_some() {
            ctx.request_repaint_after(REFRESH);
        }
    }

    fn spawn_stack_job(&mut self, job: StackJob) -> std::io::Result<()> {
        let control = BooleanControl::new();
        let (sender, receiver) = mpsc::channel();
        let (worker_job, worker_control) = (job.clone(), control.clone());
        std::thread::Builder::new()
            .name("modifier-boolean".into())
            .spawn(move || {
                // The receiver is gone when the result was no longer wanted.
                let _ = sender.send(worker_job.run(Some(&worker_control)));
            })?;
        self.stack_run = Some(Run {
            job,
            control,
            receiver,
        });
        Ok(())
    }

    fn collect_stack_result(&mut self) {
        let Some(run) = &self.stack_run else {
            return;
        };
        if !self.scene.stack_job_current(&run.job) {
            // Edited meanwhile: its result would be refused, stop it and start over.
            self.cancel_stack_job();
            return;
        }
        let outcome = match run.receiver.try_recv() {
            Ok(outcome) => outcome,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(space3d_core::BooleanError::Engine(
                "the worker stopped unexpectedly".into(),
            )
            .into()),
        };
        let Some(run) = self.stack_run.take() else {
            return;
        };
        match outcome {
            Ok(evaluation) => {
                let skipped = self.scene.apply_stack_result(&run.job, evaluation);
                if let Some((index, reason)) = skipped.as_deref().and_then(<[_]>::first) {
                    self.edit_error = Some(strings::boolean_stack_skipped(
                        index + 1,
                        &strings::mesh_error(reason),
                    ));
                }
            }
            Err(MeshError::Cancelled) => {}
            Err(err) => self.edit_error = Some(strings::mesh_error(&err)),
        }
    }

    /// Stops the worker, if any (the project was replaced, its snapshot is obsolete).
    pub(super) fn cancel_stack_job(&mut self) {
        if let Some(run) = self.stack_run.take() {
            run.control.cancel();
        }
    }

    /// How far the worker is, in percent; `None` when none runs.
    pub(super) fn stack_job_percent(&self) -> Option<u32> {
        let run = self.stack_run.as_ref()?;
        Some((run.control.progress() * 100.0).clamp(0.0, 100.0) as u32)
    }
}
