//! The worker behind the live preview of a stack with a boolean (ADR-0145). The drawing records
//! what it needs in [`LiveStacks`](crate::scene_objects::LiveStacks); each frame this starts one
//! worker on the latest request, collects what it delivered and drops everything once no preview
//! is left. A run is never interrupted by a newer request (so a long drag shows intermediate
//! results); it is stopped when the previews end.

use std::sync::mpsc::{self, TryRecvError};
use std::time::Duration;

use space3d_core::{BooleanControl, MeshError, StackJob};

use super::Shell;
use super::stack_job::Run;

/// How often the interface is redrawn while previews wait for a worker.
const REFRESH: Duration = Duration::from_millis(50);

impl Shell {
    /// `true` while something previewed (a dragged gizmo, face or modifier) can ask for a boolean.
    fn live_preview_active(&self) -> bool {
        self.modifier_preview.is_some() || self.face_preview.is_some() || self.preview.is_some()
    }

    /// Collects the result of the live worker, starts the one the last drawing asked for, and
    /// drops everything when no preview is left. Never waits.
    pub(super) fn poll_live_stacks(&mut self, ctx: &egui::Context) {
        if !self.live_preview_active() {
            self.end_live_stacks();
            return;
        }
        self.collect_live_result();
        if self.live_run.is_none()
            && let Some(job) = self.live_stacks.wanted()
            && let Err(err) = self.spawn_live_job(job)
        {
            tracing::error!("live boolean worker: {err}");
        }
        if self.live_run.is_some() || self.scene.deferred_booleans() {
            ctx.request_repaint_after(REFRESH);
        }
    }

    fn spawn_live_job(&mut self, job: StackJob) -> std::io::Result<()> {
        let control = BooleanControl::new();
        let (sender, receiver) = mpsc::channel();
        let (worker_job, worker_control) = (job.clone(), control.clone());
        std::thread::Builder::new()
            .name("live-boolean".into())
            .spawn(move || {
                let _ = sender.send(worker_job.run(Some(&worker_control)));
            })?;
        self.live_run = Some(Run {
            job,
            control,
            receiver,
        });
        Ok(())
    }

    fn collect_live_result(&mut self) {
        let Some(run) = &self.live_run else {
            return;
        };
        let outcome = match run.receiver.try_recv() {
            Ok(outcome) => outcome,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(space3d_core::BooleanError::Engine(
                "the worker stopped unexpectedly".into(),
            )
            .into()),
        };
        let Some(run) = self.live_run.take() else {
            return;
        };
        match outcome {
            Ok(evaluation) => {
                let evaluated = run.job.evaluated(evaluation);
                self.live_stacks.deliver(run.job, evaluated);
            }
            Err(MeshError::Cancelled) => {}
            Err(err) => tracing::warn!("live boolean preview failed: {err}"),
        }
    }

    /// The previews are over: stops the worker and stops showing what they got. Their results
    /// stay available to the recording of the stack (ADR-0147).
    fn end_live_stacks(&mut self) {
        if let Some(run) = self.live_run.take() {
            run.control.cancel();
        }
        self.live_stacks.end();
    }

    /// Stops the worker and forgets what the previews asked for and got (project replaced).
    pub(super) fn cancel_live_stacks(&mut self) {
        if let Some(run) = self.live_run.take() {
            run.control.cancel();
        }
        self.live_stacks.clear();
    }

    /// What the live preview already did for the recorded stack `job` (same inputs): a delivered
    /// result is installed in the scene, a run still going is handed over, otherwise nothing.
    /// A result with a skipped modifier is not reused: recomputing gives the reason to show.
    pub(super) fn reuse_live(&mut self, job: &StackJob) -> Reuse {
        if let Some(evaluated) = self.live_stacks.reusable(job)
            && evaluated.skipped.is_empty()
            && self.scene.apply_stack_evaluated(job, evaluated)
        {
            return Reuse::Installed;
        }
        match self.live_run.take_if(|run| run.job.same_inputs(job)) {
            Some(run) => Reuse::Running(run),
            None => Reuse::No,
        }
    }
}

/// What [`Shell::reuse_live`] found.
pub(super) enum Reuse {
    /// The result was installed: nothing to compute.
    Installed,
    /// The preview's worker computes exactly this stack: it carries on as the stack's own.
    Running(Run),
    /// Nothing to reuse.
    No,
}
