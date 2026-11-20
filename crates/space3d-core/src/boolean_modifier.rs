//! Evaluating booleans of a modifier stack against the scene (ADR-0143).
//!
//! A boolean modifier names another object; its geometry and transform live in the scene, so the
//! stack is evaluated with the scene at hand. The cached [`Evaluated`] remembers what each
//! boolean read ([`ToolStamp`]: the tool's mesh identity and its transform relative to the
//! node); [`Scene::resolve_links`] compares that with the scene after every edit, undo and redo
//! and re-evaluates only the nodes whose tool changed.
//!
//! A tool that is missing, is not a mesh, is the node itself or itself reads the node (a cycle)
//! cannot be used: the boolean is skipped like any failing modifier.

use std::collections::BTreeSet;

use glam::DMat4;
use space3d_mesh::{Evaluation, HalfEdgeMesh, Modifier, Tool, evaluate_with};

use crate::modifiers::Evaluated;
use crate::scene::{Node, NodeId, Scene, SceneError};
use crate::shared_mesh::SharedMesh;

/// What one boolean of a stack read when it was evaluated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ToolStamp {
    /// Raw id of the tool node.
    node: u64,
    /// Identity of the tool's displayed mesh; `None` if it could not be used.
    mesh: Option<u64>,
    /// The tool-to-node transform, bit for bit (so that a NaN does not look like a change).
    to_target: [u64; 16],
}

impl Node {
    /// The nodes the enabled booleans of this node's stack read.
    pub(crate) fn tool_ids(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.modifiers
            .iter()
            .filter(|m| m.enabled)
            .filter_map(Modifier::tool)
            .map(NodeId::from_raw)
    }
}

impl Scene {
    /// `true` if the enabled booleans of `node`, directly or through other nodes, read `target`.
    fn reads(&self, node: NodeId, target: NodeId) -> bool {
        let mut seen = BTreeSet::new();
        let mut todo = vec![node];
        while let Some(id) = todo.pop() {
            if !seen.insert(id) {
                continue;
            }
            for tool in self.node(id).into_iter().flat_map(Node::tool_ids) {
                if tool == target {
                    return true;
                }
                todo.push(tool);
            }
        }
        false
    }

    /// The node `raw` and its transform into the space of `node`, if it can be a tool of `node`.
    fn tool_node(&self, node: NodeId, raw: u64) -> Option<(&Node, DMat4)> {
        let tool = NodeId::from_raw(raw);
        if tool == node || self.reads(tool, node) {
            return None;
        }
        let to_target = self.world_matrix(node)?.inverse() * self.world_matrix(tool)?;
        Some((self.node(tool)?, to_target))
    }

    /// The tool `raw` as seen by `node` (its displayed mesh, shared, and the tool-to-node
    /// transform), if it can be used.
    pub(crate) fn tool_shared(&self, node: NodeId, raw: u64) -> Option<(SharedMesh, DMat4)> {
        let (tool, to_target) = self.tool_node(node, raw)?;
        Some((tool.shared_mesh()?.clone(), to_target))
    }

    /// The tool `raw` as seen by `node`, if it can be used.
    pub(crate) fn tool_for(&self, node: NodeId, raw: u64) -> Option<Tool<'_>> {
        let (tool, to_target) = self.tool_node(node, raw)?;
        Some(Tool {
            mesh: tool.mesh()?,
            to_target,
        })
    }

    /// What the enabled booleans of `stack` (the stack of `node`) read right now.
    pub(crate) fn tool_stamps(&self, node: NodeId, stack: &[Modifier]) -> Vec<ToolStamp> {
        stack
            .iter()
            .filter(|m| m.enabled)
            .filter_map(Modifier::tool)
            .map(|raw| {
                let tool = self.tool_for(node, raw);
                ToolStamp {
                    node: raw,
                    mesh: tool.is_some().then(|| self.mesh_id(NodeId::from_raw(raw))),
                    to_target: tool
                        .map_or(DMat4::IDENTITY, |t| t.to_target)
                        .to_cols_array()
                        .map(f64::to_bits),
                }
            })
            .collect()
    }

    fn mesh_id(&self, node: NodeId) -> u64 {
        self.node(node)
            .and_then(Node::shared_mesh)
            .map_or(0, |m| m.id())
    }

    /// Runs `stack` on `base` as the stack of node `node`, with the booleans reading the scene.
    /// `None` when no modifier is enabled: the base mesh is shown as is.
    pub fn evaluate_stack(
        &self,
        node: NodeId,
        base: &HalfEdgeMesh,
        stack: &[Modifier],
    ) -> Option<Evaluated> {
        stack.iter().any(|m| m.enabled).then(|| {
            let evaluation = evaluate_with(base, stack, &|raw| self.tool_for(node, raw));
            Evaluated::new(evaluation).with_tools(self.tool_stamps(node, stack))
        })
    }

    /// [`evaluate_with`] on `stack` as the stack of `node`, refused when a modifier cannot be
    /// applied (the first failure is reported with its position): what a command that sets or
    /// bakes a stack uses. Also returns what the booleans read.
    pub(crate) fn evaluate_strict(
        &self,
        node: NodeId,
        base: &HalfEdgeMesh,
        stack: &[Modifier],
    ) -> Result<(Evaluation, Vec<ToolStamp>), SceneError> {
        let evaluation = evaluate_with(base, stack, &|raw| self.tool_for(node, raw));
        match evaluation.skipped.first() {
            Some((index, err)) => Err(SceneError::MeshEdit(format!(
                "modifier {}: {err}",
                index + 1
            ))),
            None => Ok((evaluation, self.tool_stamps(node, stack))),
        }
    }

    /// Re-evaluates node `id` from its base mesh and its stack.
    pub(crate) fn reevaluate(&mut self, id: NodeId) {
        let deferred = self.deferred_booleans.0;
        let evaluated = self
            .node(id)
            .and_then(|n| {
                let (base, stack) = (n.base_mesh()?, &n.modifiers[..]);
                if deferred && n.tool_ids().next().is_some() {
                    // Computed by a worker; a stack that cannot even be shown is left as it was.
                    return self.evaluated_deferred(id, base, stack).ok();
                }
                Some(self.evaluate_stack(id, base, stack))
            })
            .flatten();
        if let Ok(node) = self.node_mut(id) {
            node.evaluated = evaluated;
        }
    }

    /// Brings the evaluation of every node with a boolean up to date with the tools it reads.
    /// Tools are brought up to date first (a tool may be a boolean result itself); nothing is
    /// recomputed, and the cached meshes keep their identity, when no tool changed.
    pub(crate) fn resolve_booleans(&mut self) {
        // In deferred mode the workers do it (`next_stack_job`).
        if self.deferred_booleans.0 {
            return;
        }
        let ids: Vec<NodeId> = self
            .walk()
            .into_iter()
            .map(|(id, _)| id)
            .filter(|&id| self.node(id).is_some_and(|n| n.tool_ids().next().is_some()))
            .collect();
        let mut done = BTreeSet::new();
        for id in ids {
            self.sync_boolean(id, &mut done);
        }
    }

    fn sync_boolean(&mut self, id: NodeId, done: &mut BTreeSet<NodeId>) {
        let Some(tools) = self
            .node(id)
            .map(|n| n.tool_ids().collect::<Vec<_>>())
            .filter(|tools| !tools.is_empty())
        else {
            return;
        };
        if !done.insert(id) {
            return;
        }
        for tool in tools {
            self.sync_boolean(tool, done);
        }
        let Some(node) = self.node(id) else {
            return;
        };
        let stamps = self.tool_stamps(id, &node.modifiers);
        let current = node.evaluated.as_ref().map(|e| e.tools());
        if current != Some(stamps.as_slice()) {
            self.reevaluate(id);
        }
    }
}
