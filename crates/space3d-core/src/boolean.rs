//! Booleans between two mesh nodes of the scene (union, difference, intersection).
//!
//! Destructive by design (ADR-0013): the *target* node receives the result as its new base mesh,
//! computed from what is shown (modifiers included, which are therefore baked and removed), and
//! the *tool* node is deleted (unless asked to keep it). Everything is one undo step. The target keeps its object material
//! but loses its per-face ones (the faces of the result are new).

use std::collections::BTreeMap;

use glam::DMat4;
use space3d_mesh::{BooleanControl, BooleanOp, MeshError, Modifier, boolean_with_control};

use crate::command::Command;
use crate::material::MaterialId;
use crate::modifiers::Evaluated;
use crate::scene::{NodeId, Scene, SceneError, Subtree};
use crate::shared_mesh::SharedMesh;

/// Everything a boolean between two nodes reads, taken from the scene so that the computation can
/// run on another thread (the meshes are shared, not copied) and be checked against the scene
/// afterwards.
#[derive(Debug, Clone)]
pub struct BooleanJob {
    target: SharedMesh,
    tool: SharedMesh,
    tool_to_target: DMat4,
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
        if target == tool {
            return Err(SceneError::MeshEdit(
                "a boolean needs two different objects".into(),
            ));
        }
        let mesh_of = |id: NodeId| {
            let node = scene.node(id).ok_or(SceneError::NotFound(id))?;
            let mesh = node.shared_mesh().ok_or(SceneError::NotAMesh(id))?;
            let world = scene.world_matrix(id).ok_or(SceneError::NotFound(id))?;
            Ok::<_, SceneError>((mesh.clone(), world))
        };
        let ((target, target_world), (tool, tool_world)) = (mesh_of(target)?, mesh_of(tool)?);
        Ok(Self {
            target,
            tool,
            // A flattened target (zero scale) has no inverse: `boolean` refuses the non-finite
            // matrix.
            tool_to_target: target_world.inverse() * tool_world,
            op,
        })
    }

    /// Computes the result. Slow on big meshes: meant for a worker thread, stopped and watched
    /// through `control` ([`MeshError::Cancelled`] when stopped).
    pub fn run(&self, control: Option<&BooleanControl>) -> Result<SharedMesh, MeshError> {
        boolean_with_control(
            &self.target,
            &self.tool,
            self.tool_to_target,
            self.op,
            control,
        )
        .map(SharedMesh::new)
    }

    /// `true` if `other` would give the same result: same meshes (by identity), same relative
    /// transform, same operation. Used to tell whether a result computed earlier is still valid.
    pub fn same_inputs(&self, other: &Self) -> bool {
        self.target.id() == other.target.id()
            && self.tool.id() == other.tool.id()
            && self.tool_to_target == other.tool_to_target
            && self.op == other.op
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
    BooleanJob::new(scene, target, tool, op)?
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
    /// The deleted tool; `None` when it was kept.
    tool: Option<Subtree>,
}

/// Replaces the mesh of `target` with `target op tool` and deletes `tool` (unless it is kept, see
/// [`BooleanNodes::keeping_tool`]).
///
/// Refused, leaving the scene untouched, if a node is missing or not a mesh, if the tool has
/// children (they would be deleted with it), or if the boolean itself fails (open mesh, empty
/// result...).
#[derive(Debug, Clone)]
pub struct BooleanNodes {
    target: NodeId,
    tool: NodeId,
    op: BooleanOp,
    /// Leave the tool in the scene instead of deleting it.
    keep_tool: bool,
    /// A result computed beforehand (off the UI thread) from these inputs.
    precomputed: Option<(BooleanJob, SharedMesh)>,
    replaced: Option<Replaced>,
}

impl BooleanNodes {
    /// `target` becomes `target op tool`, computed when the command is applied.
    pub fn new(target: NodeId, tool: NodeId, op: BooleanOp) -> Self {
        Self {
            target,
            tool,
            op,
            keep_tool: false,
            precomputed: None,
            replaced: None,
        }
    }

    /// Keeps `tool` in the scene, untouched, instead of deleting it (it may then have children).
    #[must_use]
    pub fn keeping_tool(mut self, keep: bool) -> Self {
        self.keep_tool = keep;
        self
    }

    /// `target` becomes `mesh`, which `job` (made by [`BooleanJob::new`] for these two nodes)
    /// computed earlier. Applying is refused if the scene no longer gives the same inputs as
    /// `job`, so a result can never land on geometry it was not computed from.
    pub fn with_result(target: NodeId, tool: NodeId, job: BooleanJob, mesh: SharedMesh) -> Self {
        Self {
            op: job.op,
            precomputed: Some((job, mesh)),
            ..Self::new(target, tool, BooleanOp::Union)
        }
    }

    fn result(&self, scene: &Scene) -> Result<SharedMesh, SceneError> {
        let Some((job, mesh)) = &self.precomputed else {
            return boolean_nodes(scene, self.target, self.tool, self.op);
        };
        if BooleanJob::new(scene, self.target, self.tool, self.op)?.same_inputs(job) {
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
        let tool = if self.keep_tool {
            None
        } else {
            if !scene.children(Some(self.tool)).is_empty() {
                return Err(SceneError::MeshEdit(
                    "the second object has children: move them out first".into(),
                ));
            }
            // The tool is a leaf, so removing it cannot take the target with it.
            Some(scene.remove_subtree(self.tool)?)
        };
        let node = scene.node_mut(self.target)?;
        self.replaced = Some(Replaced {
            edited: node.edited.replace(mesh),
            modifiers: std::mem::take(&mut node.modifiers),
            evaluated: node.evaluated.take(),
            face_materials: std::mem::take(&mut node.face_materials),
            generator: node.generator.take(),
            tool,
        });
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let replaced = self.replaced.as_ref().ok_or(SceneError::NotApplied)?;
        if let Some(tool) = &replaced.tool {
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
