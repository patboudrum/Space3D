//! Booleans between mesh nodes of the scene (union, difference, intersection).
//!
//! Destructive by design (ADR-0013): the *target* node receives the result as its new base mesh,
//! computed from what is shown (modifiers included, which are therefore baked and removed), and
//! the *tool* nodes are deleted (unless asked to keep them). Several tools may be given at once
//! (ADR-0148): the operation is chained over them, `((target op t1) op t2) ...`. Everything is
//! one undo step. The target keeps its object material but loses its per-face ones (the faces of
//! the result are new).

use std::collections::BTreeMap;

use glam::DMat4;
use space3d_mesh::{
    BooleanControl, BooleanOp, HalfEdgeMesh, MeshError, Modifier, boolean_with_control,
};

use crate::command::Command;
use crate::material::MaterialId;
use crate::modifiers::Evaluated;
use crate::scene::{NodeId, Scene, SceneError, Subtree};
use crate::shared_mesh::SharedMesh;

/// One tool of a boolean, as read from the scene.
#[derive(Debug, Clone)]
struct ToolOperand {
    mesh: SharedMesh,
    to_target: DMat4,
}

/// Everything a boolean between a node and one or several tools reads, taken from the scene so
/// that the computation can run on another thread (the meshes are shared, not copied) and be
/// checked against the scene afterwards.
#[derive(Debug, Clone)]
pub struct BooleanJob {
    target: SharedMesh,
    /// At least one, in the order they are chained.
    tools: Vec<ToolOperand>,
    op: BooleanOp,
}

impl BooleanJob {
    /// Reads `target op tool` from the scene, which is not modified.
    ///
    /// Both nodes must be meshes; their displayed geometry (after modifiers) and their world
    /// transforms are used.
    pub fn new(
        scene: &Scene,
        target: NodeId,
        tool: NodeId,
        op: BooleanOp,
    ) -> Result<Self, SceneError> {
        Self::with_tools(scene, target, &[tool], op)
    }

    /// Reads `target op t1 op t2 ...` from the scene, which is not modified. The tools are
    /// chained in the order given; at least one is needed, none may be the target or appear twice.
    pub fn with_tools(
        scene: &Scene,
        target: NodeId,
        tools: &[NodeId],
        op: BooleanOp,
    ) -> Result<Self, SceneError> {
        let invalid = |what: &str| Err(SceneError::MeshEdit(what.into()));
        if tools.is_empty() {
            return invalid("a boolean needs a second object");
        }
        if tools.contains(&target) {
            return invalid("a boolean needs two different objects");
        }
        if tools
            .iter()
            .enumerate()
            .any(|(i, tool)| tools[..i].contains(tool))
        {
            return invalid("the same object is given twice");
        }
        let mesh_of = |id: NodeId| {
            let node = scene.node(id).ok_or(SceneError::NotFound(id))?;
            let mesh = node.shared_mesh().ok_or(SceneError::NotAMesh(id))?;
            let world = scene.world_matrix(id).ok_or(SceneError::NotFound(id))?;
            Ok::<_, SceneError>((mesh.clone(), world))
        };
        let (target_mesh, target_world) = mesh_of(target)?;
        // A flattened target (zero scale) has no inverse: `boolean` refuses the non-finite
        // matrix.
        let to_target = target_world.inverse();
        let tools = tools
            .iter()
            .map(|&id| {
                let (mesh, world) = mesh_of(id)?;
                Ok(ToolOperand {
                    mesh,
                    to_target: to_target * world,
                })
            })
            .collect::<Result<_, SceneError>>()?;
        Ok(Self {
            target: target_mesh,
            tools,
            op,
        })
    }

    /// Computes the result. Slow on big meshes: meant for a worker thread, stopped and watched
    /// through `control` ([`MeshError::Cancelled`] when stopped). With several tools the
    /// progress covers the whole chain.
    pub fn run(&self, control: Option<&BooleanControl>) -> Result<SharedMesh, MeshError> {
        let count = self.tools.len() as u32;
        let mut current: Option<HalfEdgeMesh> = None;
        for (index, tool) in self.tools.iter().enumerate() {
            let stage = control.map(|c| c.stage(index as u32, count));
            let base = current.as_ref().unwrap_or_else(|| self.target.mesh());
            let next =
                boolean_with_control(base, &tool.mesh, tool.to_target, self.op, stage.as_ref())?;
            current = Some(next);
        }
        current
            .map(SharedMesh::new)
            .ok_or_else(|| MeshError::Corrupt("a boolean without a second object".into()))
    }

    /// `true` if `other` would give the same result: same meshes (by identity), same relative
    /// transforms, same operation. Used to tell whether a result computed earlier is still valid.
    pub fn same_inputs(&self, other: &Self) -> bool {
        self.target.id() == other.target.id()
            && self.op == other.op
            && self.tools.len() == other.tools.len()
            && self
                .tools
                .iter()
                .zip(&other.tools)
                .all(|(a, b)| a.mesh.id() == b.mesh.id() && a.to_target == b.to_target)
    }
}

/// The mesh of `target op tool`, in the local space of `target`. The scene is not modified.
///
/// Both nodes must be meshes; their displayed geometry (after modifiers) and their world
/// transforms are used.
pub fn boolean_nodes(
    scene: &Scene,
    target: NodeId,
    tool: NodeId,
    op: BooleanOp,
) -> Result<SharedMesh, SceneError> {
    boolean_nodes_many(scene, target, &[tool], op)
}

/// [`boolean_nodes`] with several tools, chained in the order given.
pub fn boolean_nodes_many(
    scene: &Scene,
    target: NodeId,
    tools: &[NodeId],
    op: BooleanOp,
) -> Result<SharedMesh, SceneError> {
    BooleanJob::with_tools(scene, target, tools, op)?
        .run(None)
        .map_err(|e| SceneError::MeshEdit(e.to_string()))
}

/// What [`BooleanNodes`] replaced, to put it back on undo.
#[derive(Debug, Clone)]
struct Replaced {
    edited: Option<SharedMesh>,
    modifiers: Vec<Modifier>,
    evaluated: Option<Evaluated>,
    /// Per-face materials of the target: the faces of the result are unrelated to the old ones.
    face_materials: BTreeMap<u32, MaterialId>,
    /// The generator the target came from: a boolean detaches it.
    generator: Option<space3d_gen::Recipe>,
    /// The deleted tools, in the order they were removed; empty when they were kept.
    tools: Vec<Subtree>,
}

/// Replaces the mesh of `target` with `target op tool` (for each tool, in turn) and deletes the
/// tools (unless they are kept, see [`BooleanNodes::keeping_tool`]).
///
/// Refused, leaving the scene untouched, if a node is missing or not a mesh, if a tool has
/// children (they would be deleted with it), or if the boolean itself fails (open mesh, empty
/// result...).
#[derive(Debug, Clone)]
pub struct BooleanNodes {
    target: NodeId,
    tools: Vec<NodeId>,
    op: BooleanOp,
    /// Leave the tools in the scene instead of deleting them.
    keep_tool: bool,
    /// A result computed beforehand (off the UI thread) from these inputs.
    precomputed: Option<(BooleanJob, SharedMesh)>,
    replaced: Option<Replaced>,
}

impl BooleanNodes {
    /// `target` becomes `target op tool`, computed when the command is applied.
    pub fn new(target: NodeId, tool: NodeId, op: BooleanOp) -> Self {
        Self::many(target, vec![tool], op)
    }

    /// `target` becomes `target op t1 op t2 ...`, computed when the command is applied.
    pub fn many(target: NodeId, tools: Vec<NodeId>, op: BooleanOp) -> Self {
        Self {
            target,
            tools,
            op,
            keep_tool: false,
            precomputed: None,
            replaced: None,
        }
    }

    /// Keeps the tools in the scene, untouched, instead of deleting them (they may then have
    /// children).
    #[must_use]
    pub fn keeping_tool(mut self, keep: bool) -> Self {
        self.keep_tool = keep;
        self
    }

    /// `target` becomes `mesh`, which `job` (made by [`BooleanJob::new`] for these two nodes)
    /// computed earlier. Applying is refused if the scene no longer gives the same inputs as
    /// `job`, so a result can never land on geometry it was not computed from.
    pub fn with_result(target: NodeId, tool: NodeId, job: BooleanJob, mesh: SharedMesh) -> Self {
        Self::many_with_result(target, vec![tool], job, mesh)
    }

    /// [`Self::with_result`] for a `job` made by [`BooleanJob::with_tools`] with the same tools.
    pub fn many_with_result(
        target: NodeId,
        tools: Vec<NodeId>,
        job: BooleanJob,
        mesh: SharedMesh,
    ) -> Self {
        Self {
            op: job.op,
            precomputed: Some((job, mesh)),
            ..Self::many(target, tools, BooleanOp::Union)
        }
    }

    fn result(&self, scene: &Scene) -> Result<SharedMesh, SceneError> {
        let Some((job, mesh)) = &self.precomputed else {
            return boolean_nodes_many(scene, self.target, &self.tools, self.op);
        };
        if BooleanJob::with_tools(scene, self.target, &self.tools, self.op)?.same_inputs(job) {
            Ok(mesh.clone())
        } else {
            Err(SceneError::MeshEdit(
                "the objects changed while the boolean was computed".into(),
            ))
        }
    }
}

impl Command for BooleanNodes {
    fn label_key(&self) -> &'static str {
        "scene.boolean"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let mesh = self.result(scene)?;
        let mut removed = Vec::new();
        if !self.keep_tool {
            if self
                .tools
                .iter()
                .any(|&tool| !scene.children(Some(tool)).is_empty())
            {
                return Err(SceneError::MeshEdit(
                    "the second object has children: move them out first".into(),
                ));
            }
            // The tools are leaves, so removing them cannot take the target (or each other) with
            // them. `result` found every one of them, so none of these can fail halfway.
            for &tool in &self.tools {
                removed.push(scene.remove_subtree(tool)?);
            }
        }
        let node = scene.node_mut(self.target)?;
        self.replaced = Some(Replaced {
            edited: node.edited.replace(mesh),
            modifiers: std::mem::take(&mut node.modifiers),
            evaluated: node.evaluated.take(),
            face_materials: std::mem::take(&mut node.face_materials),
            generator: node.generator.take(),
            tools: removed,
        });
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let replaced = self.replaced.as_ref().ok_or(SceneError::NotApplied)?;
        // Last removed, first put back: each one finds its siblings as it left them.
        for tool in replaced.tools.iter().rev() {
            scene.restore_subtree(tool)?;
        }
        let replaced = self.replaced.take().ok_or(SceneError::NotApplied)?;
        let node = scene.node_mut(self.target)?;
        node.edited = replaced.edited;
        node.modifiers = replaced.modifiers;
        node.evaluated = replaced.evaluated;
        node.face_materials = replaced.face_materials;
        node.generator = replaced.generator;
        Ok(())
    }
}
