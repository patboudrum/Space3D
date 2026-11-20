//! Non-destructive modifiers (mirror, array): pure functions from a base mesh to a new mesh.
//!
//! A modifier never touches its input. Every output face remembers the face it was made from, so
//! an editor can keep selecting and editing the *base* mesh while showing the modified result
//! (ADR-0012). Evaluation is deterministic: the same mesh and parameters give the same polygons.

mod array;
mod boolean;
mod clip;
mod mirror;
mod weld;

use glam::DVec3;

pub use array::{ArrayParams, MAX_ARRAY_ANGLE, MAX_ARRAY_COUNT};
pub use boolean::{BooleanParams, NO_SOURCE_FACE, Tool};
pub use clip::ClipSide;
pub use mirror::{Axis, MirrorParams, PlaneLink};

use crate::error::MeshError;
use crate::halfedge::HalfEdgeMesh;
use crate::ops::BooleanControl;
use crate::problem::{Param, ParamProblem};

/// Largest face count a modifier may produce (keeps a typo in a count from freezing the editor).
pub const MAX_MODIFIED_FACES: usize = 1_000_000;

/// What a modifier does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ModifierKind {
    /// Reflects the mesh through a plane of its local space.
    Mirror(MirrorParams),
    /// Repeats the mesh along an offset.
    Array(ArrayParams),
    /// Combines the mesh with another object's mesh.
    Boolean(BooleanParams),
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
            // Nothing to check without the tool: an unusable one is reported when applying.
            ModifierKind::Boolean(_) => Ok(()),
        }
    }

    /// Applies this modifier (ignoring [`Modifier::enabled`]). A boolean fails here: it needs a
    /// tool, see [`Modifier::apply_with`].
    pub fn apply(&self, mesh: &HalfEdgeMesh) -> Result<ModifiedMesh, MeshError> {
        self.apply_with(mesh, &|_| None)
    }

    /// [`Modifier::apply`] with `tools` finding the geometry of the object a boolean refers to
    /// (by raw node id).
    pub fn apply_with<'a>(
        &self,
        mesh: &HalfEdgeMesh,
        tools: &dyn Fn(u64) -> Option<Tool<'a>>,
    ) -> Result<ModifiedMesh, MeshError> {
        self.apply_controlled(mesh, tools, None)
    }

    /// [`Modifier::apply_with`] whose boolean can be stopped and watched through `control`
    /// ([`MeshError::Cancelled`] when stopped).
    pub fn apply_controlled<'a>(
        &self,
        mesh: &HalfEdgeMesh,
        tools: &dyn Fn(u64) -> Option<Tool<'a>>,
        control: Option<&BooleanControl>,
    ) -> Result<ModifiedMesh, MeshError> {
        match &self.kind {
            ModifierKind::Mirror(p) => mirror::mirror(mesh, p),
            ModifierKind::Array(p) => array::array(mesh, p),
            ModifierKind::Boolean(p) => boolean::apply(mesh, p, tools(p.tool), control),
        }
    }

    /// The raw id of the object this modifier reads, if it is a boolean.
    pub fn tool(&self) -> Option<u64> {
        match &self.kind {
            ModifierKind::Boolean(p) => Some(p.tool),
            _ => None,
        }
    }
}

/// The output of a modifier: a mesh and, for each of its faces, the index of the input face it
/// was made from.
#[derive(Debug, Clone, PartialEq)]
pub struct ModifiedMesh {
    /// The new mesh (validated).
    pub mesh: HalfEdgeMesh,
    /// `source_faces[i]` is the input face that produced face `i` of `mesh`, or
    /// [`NO_SOURCE_FACE`] when it comes from no single input face (a boolean).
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
    evaluate_with(base, modifiers, &|_| None)
}

/// [`evaluate`] with `tools` finding the geometry of the objects the booleans of the stack refer
/// to. Without it (or when it finds nothing) a boolean is skipped like any failing modifier.
pub fn evaluate_with<'a>(
    base: &HalfEdgeMesh,
    modifiers: &[Modifier],
    tools: &dyn Fn(u64) -> Option<Tool<'a>>,
) -> Evaluation {
    // Without a control nothing can cancel the run.
    evaluate_controlled(base, modifiers, tools, None)
        .expect("an uncontrolled run cannot be cancelled")
}

/// [`evaluate_with`] that can be stopped and watched from another thread through `control`
/// (ADR-0144). Cancelling is the only way to fail: the run stops at once with
/// [`MeshError::Cancelled`] and nothing is returned.
pub fn evaluate_controlled<'a>(
    base: &HalfEdgeMesh,
    modifiers: &[Modifier],
    tools: &dyn Fn(u64) -> Option<Tool<'a>>,
    control: Option<&BooleanControl>,
) -> Result<Evaluation, MeshError> {
    let mut mesh = base.clone();
    let mut source_faces: Vec<u32> = (0..base.face_count() as u32).collect();
    let mut skipped = Vec::new();
    for (index, modifier) in modifiers.iter().enumerate().filter(|(_, m)| m.enabled) {
        match modifier
            .check()
            .and_then(|()| modifier.apply_controlled(&mesh, tools, control))
        {
            Ok(out) => {
                source_faces = out
                    .source_faces
                    .iter()
                    .map(|&f| {
                        source_faces
                            .get(f as usize)
                            .copied()
                            .unwrap_or(NO_SOURCE_FACE)
                    })
                    .collect();
                mesh = out.mesh;
            }
            Err(MeshError::Cancelled) => return Err(MeshError::Cancelled),
            Err(err) => skipped.push((index, err)),
        }
    }
    Ok(Evaluation {
        mesh,
        source_faces,
        skipped,
    })
}

fn check_vec(v: DVec3, param: Param) -> Result<(), MeshError> {
    if v.is_finite() {
        Ok(())
    } else {
        Err(MeshError::InvalidParameter {
            param,
            problem: ParamProblem::NotFinite,
        })
    }
}

#[cfg(test)]
mod tests;
