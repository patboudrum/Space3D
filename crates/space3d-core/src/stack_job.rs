//! Evaluating the booleans of a modifier stack off the interface thread (ADR-0144).
//!
//! In *deferred* mode ([`Scene::set_deferred_booleans`]) the scene never computes a boolean
//! itself: a stack that holds one is evaluated with the boolean left out (quick), recorded as out
//! of date, and keeps showing its previous result until a worker has computed the new one.
//! [`Scene::next_stack_job`] hands out a snapshot of the next out-of-date stack (the tools it
//! reads are brought up to date first), [`StackJob::run`] computes it from the snapshot alone, and
//! [`Scene::apply_stack_result`] installs the result **only if the scene still holds what the
//! worker read** (same base mesh, stack and tools), so an edit made meanwhile is never overwritten.

use std::collections::BTreeSet;

use glam::DMat4;
use space3d_mesh::{
    BooleanControl, Evaluation, HalfEdgeMesh, MeshError, Modifier, Tool, evaluate_controlled,
    evaluate_with,
};

use crate::boolean_modifier::ToolStamp;
use crate::modifiers::Evaluated;
use crate::scene::{Node, NodeId, Scene, SceneError};
use crate::shared_mesh::SharedMesh;

/// A snapshot of one node's stack and of the tools it reads: everything a worker needs.
#[derive(Debug, Clone)]
pub struct StackJob {
    node: NodeId,
    base: SharedMesh,
    stack: Vec<Modifier>,
    /// Each tool the enabled booleans name, as the scene had it (`None`: unusable).
    tools: Vec<(u64, Option<(SharedMesh, DMat4)>)>,
    stamps: Vec<ToolStamp>,
}

impl StackJob {
    /// The node whose stack is computed.
    pub fn node(&self) -> NodeId {
        self.node
    }

    /// `true` when `other` reads exactly what `self` reads (node, base mesh, stack and tools):
    /// the same result would come out of both.
    pub fn same_inputs(&self, other: &Self) -> bool {
        self.node == other.node
            && self.base.id() == other.base.id()
            && self.stack == other.stack
            && self.stamps == other.stamps
    }

    /// The result of [`Self::run`] as a displayable evaluation of the stack this job read.
    pub fn evaluated(&self, evaluation: Evaluation) -> Evaluated {
        Evaluated::new(evaluation).with_tools(self.stamps.clone())
    }

    /// Runs the stack, booleans included; `control` stops it ([`MeshError::Cancelled`]) and
    /// reports progress. Touches no scene, so it can run on any thread.
    pub fn run(&self, control: Option<&BooleanControl>) -> Result<Evaluation, MeshError> {
        evaluate_controlled(
            self.base.mesh(),
            &self.stack,
            &|raw| {
                let (_, tool) = self.tools.iter().find(|(id, _)| *id == raw)?;
                let (mesh, to_target) = tool.as_ref()?;
                Some(Tool {
                    mesh: mesh.mesh(),
                    to_target: *to_target,
                })
            },
            control,
        )
    }
}

impl Scene {
    /// `true` when booleans are computed by workers instead of by the scene.
    pub fn deferred_booleans(&self) -> bool {
        self.deferred_booleans.0
    }

    /// Chooses who computes the booleans of the stacks: the scene itself, at once (the default,
    /// what tests and headless tools want), or a worker the caller runs (see the module docs).
    pub fn set_deferred_booleans(&mut self, deferred: bool) {
        self.deferred_booleans.0 = deferred;
    }

    /// The stack of `node` evaluated with its booleans left out, for a scene in deferred mode:
    /// the other modifiers must still apply and every boolean must have a usable tool, otherwise
    /// the same refusal as the strict evaluation. What it returns is recorded as out of date.
    pub(crate) fn evaluate_deferred(
        &self,
        node: NodeId,
        base: &HalfEdgeMesh,
        stack: &[Modifier],
    ) -> Result<Evaluation, SceneError> {
        let mut evaluation = evaluate_with(base, stack, &|_| None);
        let refusal = evaluation.skipped.iter().find_map(|(index, err)| {
            let unusable = match stack[*index].tool() {
                Some(raw) => self.tool_for(node, raw).is_none(),
                None => true,
            };
            unusable.then(|| SceneError::MeshEdit(format!("modifier {}: {err}", index + 1)))
        });
        if let Some(refusal) = refusal {
            return Err(refusal);
        }
        // A boolean waiting for its worker is not a failure: no "skipped" mark.
        evaluation
            .skipped
            .retain(|(i, _)| stack[*i].tool().is_none());
        Ok(evaluation)
    }

    /// [`Self::evaluate_deferred`] as a cached evaluation, `None` when no modifier is enabled.
    pub(crate) fn evaluated_deferred(
        &self,
        node: NodeId,
        base: &HalfEdgeMesh,
        stack: &[Modifier],
    ) -> Result<Option<Evaluated>, SceneError> {
        if !stack.iter().any(|m| m.enabled) {
            return Ok(None);
        }
        // No stamps: the booleans are out of date until a worker has computed them.
        Ok(Some(Evaluated::new(
            self.evaluate_deferred(node, base, stack)?,
        )))
    }

    /// `true` if the cached evaluation of `node` does not reflect what its booleans read.
    fn stack_stale(&self, node: &Node, id: NodeId) -> bool {
        if node.tool_ids().next().is_none() {
            return false;
        }
        let stamps = self.tool_stamps(id, &node.modifiers);
        node.evaluated.as_ref().map(Evaluated::tools) != Some(stamps.as_slice())
    }

    /// A snapshot of the next stack whose booleans are out of date, if any. A stack that reads
    /// another out-of-date stack waits for it: the tool must be final before it is read.
    pub fn next_stack_job(&self) -> Option<StackJob> {
        let stale: BTreeSet<NodeId> = self
            .walk()
            .into_iter()
            .map(|(id, _)| id)
            .filter(|&id| self.node(id).is_some_and(|n| self.stack_stale(n, id)))
            .collect();
        let id = stale.iter().copied().find(|&id| {
            // A tool that cannot be used (missing, a cycle) is not waited for: it is skipped.
            let node = self.node(id).into_iter().flat_map(Node::tool_ids);
            node.filter(|&tool| self.tool_for(id, tool.raw()).is_some())
                .all(|tool| !stale.contains(&tool))
        })?;
        self.stack_job(id)
    }

    /// A snapshot of `stack` run on `base` as the stack of `node`, for a stack that is being
    /// edited and not recorded: the live preview computes it on a worker like a recorded one.
    pub fn preview_stack_job(
        &self,
        node: NodeId,
        base: &SharedMesh,
        stack: &[Modifier],
    ) -> StackJob {
        let tools = stack
            .iter()
            .filter(|m| m.enabled)
            .filter_map(Modifier::tool)
            .map(|raw| (raw, self.tool_shared(node, raw)))
            .collect();
        StackJob {
            node,
            base: base.clone(),
            stack: stack.to_vec(),
            stamps: self.tool_stamps(node, stack),
            tools,
        }
    }

    /// `stack` on `base` with its booleans left out: what is shown while a worker computes them.
    pub fn evaluate_without_booleans(&self, base: &HalfEdgeMesh, stack: &[Modifier]) -> Evaluated {
        let mut evaluation = evaluate_with(base, stack, &|_| None);
        evaluation
            .skipped
            .retain(|(i, _)| stack[*i].tool().is_none());
        Evaluated::new(evaluation)
    }

    /// Shows, for every node whose stack holds a boolean, the stack without it (deferred mode
    /// only): what a freshly loaded scene displays until the workers have run. A stack that
    /// cannot even be shown that way keeps the evaluation it has.
    pub(crate) fn show_pending_booleans(&mut self) {
        if !self.deferred_booleans.0 {
            return;
        }
        let ids: Vec<NodeId> = self.walk().into_iter().map(|(id, _)| id).collect();
        for id in ids {
            let shown = self
                .node(id)
                .filter(|n| n.tool_ids().next().is_some())
                .and_then(|n| {
                    self.evaluated_deferred(id, n.base_mesh()?, &n.modifiers)
                        .ok()
                });
            if let (Some(shown), Ok(node)) = (shown, self.node_mut(id)) {
                node.evaluated = shown;
            }
        }
    }

    /// `true` when the evaluation of `id` and of every tool it reads, tools of tools included,
    /// is up to date: nothing is waiting for a worker.
    pub fn stack_settled(&self, id: NodeId) -> bool {
        let mut todo = vec![id];
        let mut seen = BTreeSet::new();
        while let Some(id) = todo.pop() {
            let Some(node) = self.node(id).filter(|_| seen.insert(id)) else {
                continue;
            };
            if self.stack_stale(node, id) {
                return false;
            }
            todo.extend(
                node.tool_ids()
                    .filter(|t| self.tool_for(id, t.raw()).is_some()),
            );
        }
        true
    }

    /// A snapshot of the stack of `id` to bake it ([`crate::ApplyModifiers::with_result`]) when an
    /// enabled boolean makes that slow; `None` when there is none (apply it directly, at once).
    pub fn apply_stack_job(&self, id: NodeId) -> Option<StackJob> {
        let node = self.node(id)?;
        node.modifiers
            .iter()
            .any(|m| m.enabled && m.tool().is_some())
            .then(|| self.stack_job(id))?
    }

    fn stack_job(&self, id: NodeId) -> Option<StackJob> {
        let node = self.node(id)?;
        let stack = node.modifiers.clone();
        let tools = stack
            .iter()
            .filter(|m| m.enabled)
            .filter_map(Modifier::tool)
            .map(|raw| (raw, self.tool_shared(id, raw)))
            .collect();
        Some(StackJob {
            node: id,
            base: node.base_shared_mesh()?.clone(),
            stamps: self.tool_stamps(id, &stack),
            stack,
            tools,
        })
    }

    /// `true` while `job` still describes what the scene holds: same node, base mesh, stack and
    /// tools. A worker whose job is no longer current can stop.
    pub fn stack_job_current(&self, job: &StackJob) -> bool {
        self.node(job.node).is_some_and(|node| {
            node.modifiers == job.stack
                && node.base_shared_mesh().map(SharedMesh::id) == Some(job.base.id())
                && self.tool_stamps(job.node, &job.stack) == job.stamps
        })
    }

    /// Installs the result of `job`. `None` (nothing changed) if the scene no longer holds what
    /// the job read; otherwise the modifiers that failed and were skipped, with the reason (the
    /// first thing a user wants to know when a boolean leaves nothing).
    pub fn apply_stack_result(
        &mut self,
        job: &StackJob,
        evaluation: Evaluation,
    ) -> Option<Vec<(usize, String)>> {
        if !self.stack_job_current(job) {
            return None;
        }
        let skipped = evaluation
            .skipped
            .iter()
            .map(|(i, err)| (*i, err.to_string()))
            .collect();
        let evaluated = Evaluated::new(evaluation).with_tools(job.stamps.clone());
        self.node_mut(job.node).ok()?.evaluated = Some(evaluated);
        Some(skipped)
    }

    /// Installs an already computed evaluation of `job` (what [`StackJob::evaluated`] made of a
    /// live preview of the same inputs). `false` (nothing changed) if the scene no longer holds
    /// what the job read.
    pub fn apply_stack_evaluated(&mut self, job: &StackJob, evaluated: Evaluated) -> bool {
        if !self.stack_job_current(job) {
            return false;
        }
        match self.node_mut(job.node) {
            Ok(node) => {
                node.evaluated = Some(evaluated);
                true
            }
            Err(_) => false,
        }
    }
}
