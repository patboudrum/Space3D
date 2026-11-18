//! Non-destructive modifiers (mirror, array): pure functions from a base mesh to a new mesh.
//!
//! A modifier never touches its input. Every output face remembers the face it was made from, so
//! an editor can keep selecting and editing the *base* mesh while showing the modified result
//! (ADR-0012). Evaluation is deterministic: the same mesh and parameters give the same polygons.

mod array;
mod clip;
mod mirror;
mod weld;

use glam::DVec3;

pub use array::{ArrayParams, MAX_ARRAY_ANGLE, MAX_ARRAY_COUNT};
pub use clip::ClipSide;
pub use mirror::{Axis, MirrorParams, PlaneLink};

use crate::error::MeshError;
use crate::halfedge::HalfEdgeMesh;

/// Largest face count a modifier may produce (keeps a typo in a count from freezing the editor).
pub const MAX_MODIFIED_FACES: usize = 1_000_000;

/// What a modifier does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ModifierKind {
    /// Reflects the mesh through a plane of its local space.
    Mirror(MirrorParams),
    /// Repeats the mesh along an offset.
    Array(ArrayParams),
}

/// One entry of a modifier stack.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Modifier {
    /// A disabled modifier stays in the stack but is skipped.
    pub enabled: bool,
    /// The operation and its parameters.
    pub kind: ModifierKind,
}

impl Modifier {
    /// An enabled modifier.
    pub fn new(kind: ModifierKind) -> Self {
        Self {
            enabled: true,
            kind,
        }
    }

    /// Checks the parameters alone (not the mesh they will be applied to).
    pub fn check(&self) -> Result<(), MeshError> {
        match &self.kind {
            ModifierKind::Mirror(p) => p.check(),
            ModifierKind::Array(p) => p.check(),
        }
    }

    /// Applies this modifier (ignoring [`Modifier::enabled`]).
    pub fn apply(&self, mesh: &HalfEdgeMesh) -> Result<ModifiedMesh, MeshError> {
        match &self.kind {
            ModifierKind::Mirror(p) => mirror::mirror(mesh, p),
            ModifierKind::Array(p) => array::array(mesh, p),
        }
    }
}

/// The output of a modifier: a mesh and, for each of its faces, the index of the input face it
/// was made from.
#[derive(Debug, Clone, PartialEq)]
pub struct ModifiedMesh {
    /// The new mesh (validated).
    pub mesh: HalfEdgeMesh,
    /// `source_faces[i]` is the input face that produced face `i` of `mesh`.
    pub source_faces: Vec<u32>,
}

/// Result of running a whole stack.
#[derive(Debug, Clone, PartialEq)]
pub struct Evaluation {
    /// The final mesh.
    pub mesh: HalfEdgeMesh,
    /// For each face of `mesh`, the face of the *base* mesh it comes from.
    pub source_faces: Vec<u32>,
    /// Indices of the enabled modifiers that failed and were skipped, with the reason.
    pub skipped: Vec<(usize, MeshError)>,
}

/// Runs `modifiers` in order on `base`. A modifier that fails (bad parameters, or a mesh it cannot
/// handle) is skipped and reported in [`Evaluation::skipped`], so a stack always yields a mesh.
pub fn evaluate(base: &HalfEdgeMesh, modifiers: &[Modifier]) -> Evaluation {
    let mut mesh = base.clone();
    let mut source_faces: Vec<u32> = (0..base.face_count() as u32).collect();
    let mut skipped = Vec::new();
    for (index, modifier) in modifiers.iter().enumerate().filter(|(_, m)| m.enabled) {
        match modifier.check().and_then(|()| modifier.apply(&mesh)) {
            Ok(out) => {
                source_faces = out
                    .source_faces
                    .iter()
                    .map(|&f| source_faces[f as usize])
                    .collect();
                mesh = out.mesh;
            }
            Err(err) => skipped.push((index, err)),
        }
    }
    Evaluation {
        mesh,
        source_faces,
        skipped,
    }
}

fn check_vec(v: DVec3, name: &'static str) -> Result<(), MeshError> {
    if v.is_finite() {
        Ok(())
    } else {
        Err(MeshError::InvalidParameter {
            name,
            reason: "must be finite",
        })
    }
}

#[cfg(test)]
mod tests;
