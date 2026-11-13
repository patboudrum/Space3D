//! Booleans between two mesh nodes of the scene (union, difference, intersection).
//!
//! Destructive by design (ADR-0013): the *target* node receives the result as its new base mesh,
//! computed from what is shown (modifiers included, which are therefore baked and removed), and
//! the *tool* node is deleted. Everything is one undo step. The target keeps its object material
//! but loses its per-face ones (the faces of the result are new).

use std::collections::BTreeMap;

use space3d_mesh::{BooleanOp, Modifier, boolean};

use crate::command::Command;
use crate::material::MaterialId;
use crate::modifiers::Evaluated;
use crate::scene::{NodeId, Scene, SceneError, Subtree};
use crate::shared_mesh::SharedMesh;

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
    if target == tool {
        return Err(SceneError::MeshEdit(
            "a boolean needs two different objects".into(),
        ));
    }
    let mesh_of = |id: NodeId| {
        let node = scene.node(id).ok_or(SceneError::NotFound(id))?;
        let mesh = node.mesh().ok_or(SceneError::NotAMesh(id))?;
        let world = scene.world_matrix(id).ok_or(SceneError::NotFound(id))?;
        Ok::<_, SceneError>((mesh, world))
    };
    let ((a, a_world), (b, b_world)) = (mesh_of(target)?, mesh_of(tool)?);
    // A flattened target (zero scale) has no inverse: `boolean` refuses the non-finite matrix.
    let b_to_a = a_world.inverse() * b_world;
    boolean(a, b, b_to_a, op)
        .map(SharedMesh::new)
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
    tool: Subtree,
}

/// Replaces the mesh of `target` with `target op tool` and deletes `tool`.
///
/// Refused, leaving the scene untouched, if a node is missing or not a mesh, if the tool has
/// children (they would be deleted with it), or if the boolean itself fails (open mesh, empty
/// result...).
#[derive(Debug, Clone)]
pub struct BooleanNodes {
    target: NodeId,
    tool: NodeId,
    op: BooleanOp,
    replaced: Option<Replaced>,
}

impl BooleanNodes {
    /// `target` becomes `target op tool`.
    pub fn new(target: NodeId, tool: NodeId, op: BooleanOp) -> Self {
        Self {
            target,
            tool,
            op,
            replaced: None,
        }
    }
}

impl Command for BooleanNodes {
    fn label_key(&self) -> &'static str {
        "scene.boolean"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let mesh = boolean_nodes(scene, self.target, self.tool, self.op)?;
        if !scene.children(Some(self.tool)).is_empty() {
            return Err(SceneError::MeshEdit(
                "the second object has children: move them out first".into(),
            ));
        }
        // The tool is a leaf, so removing it cannot take the target with it.
        let tool = scene.remove_subtree(self.tool)?;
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
        scene.restore_subtree(&replaced.tool)?;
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
