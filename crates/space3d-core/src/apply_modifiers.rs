//! "Apply" the modifier stack: bake what is shown into the node's base mesh.
//!
//! The enabled modifiers are run on the base mesh and their result becomes the new base mesh;
//! they leave the stack. Disabled modifiers stay (switched off, they showed nothing). Per-face
//! materials follow their faces: every face of the result inherits the override of the base face
//! it was made from (mirror and array copies included). The recipe of a generated mesh is
//! detached, as for any hand edit. One undo step.

use std::collections::BTreeMap;

use space3d_mesh::{Evaluation, Modifier};

use crate::command::Command;
use crate::material::MaterialId;
use crate::modifiers::Evaluated;
use crate::scene::{NodeId, Scene, SceneError};
use crate::shared_mesh::SharedMesh;
use crate::stack_job::StackJob;

/// What [`ApplyModifiers`] replaced, to put it back on undo.
#[derive(Debug, Clone)]
struct Replaced {
    edited: Option<SharedMesh>,
    modifiers: Vec<Modifier>,
    evaluated: Option<Evaluated>,
    face_materials: BTreeMap<u32, MaterialId>,
    generator: Option<space3d_gen::Recipe>,
}

/// Bakes the enabled modifiers of a mesh node into its base mesh.
///
/// Refused, leaving the scene untouched, if the node is not a mesh, if no modifier is enabled
/// (nothing to apply) or if one of them cannot be applied.
#[derive(Debug, Clone)]
pub struct ApplyModifiers {
    id: NodeId,
    /// A result computed beforehand (off the UI thread) from this snapshot of the stack.
    precomputed: Option<(StackJob, Evaluation)>,
    replaced: Option<Replaced>,
}

impl ApplyModifiers {
    /// Bakes the stack of node `id`.
    pub fn new(id: NodeId) -> Self {
        Self {
            id,
            precomputed: None,
            replaced: None,
        }
    }

    /// Bakes the stack of `job`'s node into `evaluation`, which [`StackJob::run`] computed from
    /// it. Applying is refused if the scene no longer holds what the job read (same base mesh,
    /// stack and tools) or if a modifier failed.
    pub fn with_result(job: StackJob, evaluation: Evaluation) -> Self {
        Self {
            id: job.node(),
            precomputed: Some((job, evaluation)),
            replaced: None,
        }
    }

    fn evaluation(&self, scene: &Scene) -> Result<Evaluation, SceneError> {
        let node = scene.node(self.id).ok_or(SceneError::NotFound(self.id))?;
        let base = node.base_mesh().ok_or(SceneError::NotAMesh(self.id))?;
        let Some((job, evaluation)) = &self.precomputed else {
            return Ok(scene.evaluate_strict(self.id, base, &node.modifiers)?.0);
        };
        if !scene.stack_job_current(job) {
            return Err(SceneError::MeshEdit(
                "the objects changed while the modifiers were computed".into(),
            ));
        }
        match evaluation.skipped.first() {
            Some((index, err)) => Err(SceneError::MeshEdit(format!(
                "modifier {}: {err}",
                index + 1
            ))),
            None => Ok(evaluation.clone()),
        }
    }
}

impl Command for ApplyModifiers {
    fn label_key(&self) -> &'static str {
        "scene.apply_modifiers"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let node = scene.node(self.id).ok_or(SceneError::NotFound(self.id))?;
        if node.base_mesh().is_none() {
            return Err(SceneError::NotAMesh(self.id));
        }
        if !node.modifiers.iter().any(|m| m.enabled) {
            return Err(SceneError::MeshEdit("no enabled modifier to apply".into()));
        }
        let evaluation = self.evaluation(scene)?;
        let node = scene.node_mut(self.id)?;
        let face_materials = evaluation
            .source_faces
            .iter()
            .enumerate()
            .filter_map(|(face, source)| Some((face as u32, *node.face_materials.get(source)?)))
            .collect();
        let remaining: Vec<Modifier> = node
            .modifiers
            .iter()
            .filter(|m| !m.enabled)
            .cloned()
            .collect();
        self.replaced = Some(Replaced {
            edited: node.edited.replace(SharedMesh::new(evaluation.mesh)),
            modifiers: std::mem::replace(&mut node.modifiers, remaining),
            evaluated: node.evaluated.take(),
            face_materials: std::mem::replace(&mut node.face_materials, face_materials),
            generator: node.generator.take(),
        });
        // Only disabled modifiers are left: nothing is shown through them.
        node.refresh_evaluation();
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let replaced = self.replaced.take().ok_or(SceneError::NotApplied)?;
        let node = scene.node_mut(self.id)?;
        node.edited = replaced.edited;
        node.modifiers = replaced.modifiers;
        node.evaluated = replaced.evaluated;
        node.face_materials = replaced.face_materials;
        node.generator = replaced.generator;
        Ok(())
    }
}
