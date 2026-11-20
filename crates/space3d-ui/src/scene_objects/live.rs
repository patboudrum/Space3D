//! Booleans of a stack being edited, computed off the interface thread (ADR-0145).
//!
//! While a parameter or a gizmo is dragged the viewport re-evaluates the stack every frame. A
//! boolean can take far longer than a frame, so in a scene whose booleans are deferred the drawing
//! asks [`LiveStacks`] instead: it answers with the result that matches what is asked, or with the
//! last result it has for the node (or the stack without its booleans) while it records what a
//! worker has to compute. The shell runs that worker (`shell/live_stack.rs`).

use std::sync::Mutex;

use space3d_core::{Evaluated, Modifier, NodeId, Scene, SharedMesh, StackJob};

/// A result with the snapshot it was computed from.
type Done = (StackJob, Evaluated);

/// Per node: what the last drawing needed and has no result for yet, and the latest result.
#[derive(Default)]
struct State {
    wanted: Vec<StackJob>,
    done: Vec<Done>,
    /// Results of previews that ended, kept so recording the stack can reuse them.
    kept: Vec<Done>,
}

/// What the live previews ask for and what the worker delivered.
#[derive(Default)]
pub(crate) struct LiveStacks {
    state: Mutex<State>,
}

impl LiveStacks {
    /// `stack` run on `base` as the stack of `node`. Without a boolean, or in a scene that
    /// computes them itself, it is evaluated at once; otherwise the answer comes from the worker
    /// (see the module docs) and `None` means that no modifier is enabled.
    pub(crate) fn evaluate(
        &self,
        scene: &Scene,
        node: NodeId,
        base: &SharedMesh,
        stack: &[Modifier],
    ) -> Option<Evaluated> {
        let has_boolean = stack.iter().any(|m| m.enabled && m.tool().is_some());
        if !has_boolean || !scene.deferred_booleans() {
            return scene.evaluate_stack(node, base, stack);
        }
        let job = scene.preview_stack_job(node, base, stack);
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.wanted.retain(|w| w.node() != node);
        let known = state.done.iter().find(|(done, _)| done.node() == node);
        if let Some((done, evaluated)) = known
            && done.same_inputs(&job)
        {
            return Some(evaluated.clone());
        }
        let shown = match known {
            Some((_, evaluated)) => evaluated.clone(),
            None => scene.evaluate_without_booleans(base, stack),
        };
        state.wanted.push(job);
        Some(shown)
    }

    /// The snapshot to compute next, if the last drawing asked for one.
    pub(crate) fn wanted(&self) -> Option<StackJob> {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.wanted.first().cloned()
    }

    /// Records a result of the worker.
    pub(crate) fn deliver(&self, job: StackJob, evaluated: Evaluated) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.wanted.retain(|w| !w.same_inputs(&job));
        state.done.retain(|(done, _)| done.node() != job.node());
        state.done.push((job, evaluated));
    }

    /// The previews are over: forgets what they asked for and stops showing their results, but
    /// keeps the results for [`Self::reusable`] (one per node, the latest).
    pub(crate) fn end(&self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.wanted.clear();
        let done = std::mem::take(&mut state.done);
        for entry in done {
            state.kept.retain(|(kept, _)| kept.node() != entry.0.node());
            state.kept.push(entry);
        }
    }

    /// The result already computed for exactly what `job` reads, if a preview delivered one.
    pub(crate) fn reusable(&self, job: &StackJob) -> Option<Evaluated> {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state
            .done
            .iter()
            .chain(&state.kept)
            .find(|(done, _)| done.same_inputs(job))
            .map(|(_, evaluated)| evaluated.clone())
    }

    /// Forgets everything: the project was replaced.
    pub(crate) fn clear(&self) {
        *self.state.lock().unwrap_or_else(|e| e.into_inner()) = State::default();
    }
}
