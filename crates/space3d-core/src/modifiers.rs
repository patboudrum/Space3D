//! The evaluated result of a node's modifier stack (non-destructive mirror, array...).
//!
//! The node keeps its *base* mesh (the primitive or the edited mesh) and its stack; the mesh that
//! is drawn and picked is evaluated from them whenever either changes and cached next to them, so
//! an undo restores both the stack and the cached mesh with its GPU identity (ADR-0012).

use std::sync::Arc;

use space3d_mesh::{Evaluation, HalfEdgeMesh, Modifier, evaluate};

use crate::shared_mesh::SharedMesh;

/// A node's base mesh run through its modifier stack.
#[derive(Debug, Clone, PartialEq)]
pub struct Evaluated {
    /// The mesh to draw and pick.
    pub mesh: SharedMesh,
    /// Indices of the enabled modifiers that could not be applied and were skipped.
    pub skipped: Vec<usize>,
    source_faces: Arc<[u32]>,
}

impl Evaluated {
    pub(crate) fn new(evaluation: Evaluation) -> Self {
        Self {
            skipped: evaluation.skipped.iter().map(|(i, _)| *i).collect(),
            source_faces: evaluation.source_faces.into(),
            mesh: SharedMesh::new(evaluation.mesh),
        }
    }

    /// The face of the base mesh that face `face` of the evaluated mesh was made from.
    pub fn base_face(&self, face: u32) -> Option<u32> {
        self.source_faces.get(face as usize).copied()
    }

    /// The first evaluated face made from base face `face` (the original, not a copy of it);
    /// `None` if that face does not survive the stack (e.g. a face lying in a mirror plane).
    pub fn display_face(&self, face: u32) -> Option<u32> {
        self.source_faces
            .iter()
            .position(|&source| source == face)
            .map(|i| i as u32)
    }
}

/// Runs `modifiers` on `base`. `None` when no modifier is enabled: the base mesh is shown as is.
pub fn evaluate_modifiers(base: &HalfEdgeMesh, modifiers: &[Modifier]) -> Option<Evaluated> {
    modifiers
        .iter()
        .any(|m| m.enabled)
        .then(|| Evaluated::new(evaluate(base, modifiers)))
}
