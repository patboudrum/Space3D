//! The evaluated result of a node's modifier stack (non-destructive mirror, array...).
//!
//! The node keeps its *base* mesh (the primitive or the edited mesh) and its stack; the mesh that
//! is drawn and picked is evaluated from them whenever either changes and cached next to them, so
//! an undo restores both the stack and the cached mesh with its GPU identity (ADR-0012).

use std::sync::Arc;

use space3d_mesh::{Evaluation, HalfEdgeMesh, Modifier, NO_SOURCE_FACE, evaluate};

use crate::boolean_modifier::ToolStamp;
use crate::shared_mesh::SharedMesh;

/// A node's base mesh run through its modifier stack.
#[derive(Debug, Clone, PartialEq)]
pub struct Evaluated {
    /// The mesh to draw and pick.
    pub mesh: SharedMesh,
    /// Indices of the enabled modifiers that could not be applied and were skipped.
    pub skipped: Vec<usize>,
    source_faces: Arc<[u32]>,
    tools: Vec<ToolStamp>,
}

impl Evaluated {
    pub(crate) fn new(evaluation: Evaluation) -> Self {
        Self {
            skipped: evaluation.skipped.iter().map(|(i, _)| *i).collect(),
            source_faces: evaluation.source_faces.into(),
            mesh: SharedMesh::new(evaluation.mesh),
            tools: Vec::new(),
        }
    }

    /// Records what the booleans of the stack read (see `Scene::resolve_booleans`).
    pub(crate) fn with_tools(mut self, tools: Vec<ToolStamp>) -> Self {
        self.tools = tools;
        self
    }

    pub(crate) fn tools(&self) -> &[ToolStamp] {
        &self.tools
    }

    /// The face of the base mesh that face `face` of the evaluated mesh was made from; `None` for
    /// a face that no base face produced (the faces a boolean builds).
    pub fn base_face(&self, face: u32) -> Option<u32> {
        self.source_faces
            .get(face as usize)
            .copied()
            .filter(|&source| source != NO_SOURCE_FACE)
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

/// Runs `modifiers` on `base`, outside any scene: a boolean has no tool to read and is skipped
/// (use [`crate::Scene::evaluate_stack`] for a node of a scene). `None` when no modifier is
/// enabled: the base mesh is shown as is.
pub fn evaluate_modifiers(base: &HalfEdgeMesh, modifiers: &[Modifier]) -> Option<Evaluated> {
    modifiers
        .iter()
        .any(|m| m.enabled)
        .then(|| Evaluated::new(evaluate(base, modifiers)))
}
