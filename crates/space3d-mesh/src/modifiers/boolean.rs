//! Boolean modifier: the mesh combined with *another object's* mesh (ADR-0143).
//!
//! The modifier stores only which object is the tool and which operation to run; the tool's
//! geometry is handed in at evaluation time through a [`Tool`] lookup, so the parameters stay
//! `Copy` and a file never embeds a second mesh. The boolean engine does not say which input face
//! each output face comes from, so the faces of the result have no source face
//! ([`NO_SOURCE_FACE`]).

use glam::DMat4;

use super::ModifiedMesh;
use crate::error::MeshError;
use crate::halfedge::HalfEdgeMesh;
use crate::ops::{BooleanControl, BooleanOp, boolean_with_control};

/// `source_faces` entry of a face that was built by a boolean: it comes from no single face of the
/// base mesh.
pub const NO_SOURCE_FACE: u32 = u32::MAX;

/// Parameters of the boolean modifier: `mesh op tool`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BooleanParams {
    /// Union, difference or intersection.
    pub op: BooleanOp,
    /// Raw id of the node whose mesh is the second operand.
    pub tool: u64,
}

/// The second operand of a boolean modifier, as found by the caller.
#[derive(Debug, Clone, Copy)]
pub struct Tool<'a> {
    /// The tool's geometry, in its own space.
    pub mesh: &'a HalfEdgeMesh,
    /// Moves the tool's space into the space of the mesh the modifier is applied to.
    pub to_target: DMat4,
}

/// Runs the boolean. `tool` is `None` when the tool object cannot be found; `control` lets
/// another thread stop it and watch it (ADR-0144).
pub(super) fn apply(
    mesh: &HalfEdgeMesh,
    params: &BooleanParams,
    tool: Option<Tool<'_>>,
    control: Option<&BooleanControl>,
) -> Result<ModifiedMesh, MeshError> {
    let tool = tool.ok_or(MeshError::InvalidParameter {
        name: "tool",
        reason: "the object is missing, is not a mesh or is the object itself",
    })?;
    let result = boolean_with_control(mesh, tool.mesh, tool.to_target, params.op, control)?;
    Ok(ModifiedMesh {
        source_faces: vec![NO_SOURCE_FACE; result.face_count()],
        mesh: result,
    })
}
