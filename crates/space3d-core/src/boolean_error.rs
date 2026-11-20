//! Why a boolean was refused before or instead of being computed, and why a mesh edit
//! refuses its selection.
//!
//! The messages are English, for the log; an interface matches on the variant to show its own
//! text (the engine's own failures are [`space3d_mesh::BooleanError`], carried by
//! [`SceneError::Mesh`](crate::SceneError::Mesh)).

use thiserror::Error;

/// A boolean (command or modifier bake) that cannot go ahead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum BooleanRefusal {
    /// No second object was given.
    #[error("a boolean needs a second object")]
    NeedsTool,
    /// The second object is the target itself.
    #[error("a boolean needs two different objects")]
    SameObject,
    /// An object is given twice in the list of second objects.
    #[error("the same object is given twice")]
    DuplicateTool,
    /// A second object that would be removed still has children.
    #[error("the second object has children: move them out first")]
    ToolHasChildren,
    /// Another boolean or "apply" is still being computed.
    #[error("another boolean is still being computed")]
    Busy,
    /// A boolean of the stack has not been computed yet.
    #[error("a boolean of the stack is not computed yet")]
    Waiting,
    /// A result computed in the background is no longer valid: the objects changed meanwhile.
    #[error("the objects changed while the result was computed")]
    Stale,
}

/// A mesh edit whose selection cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SelectionError {
    /// No face is selected.
    #[error("no face is selected")]
    NoFace,
    /// A selected face does not exist.
    #[error("a selected face does not exist")]
    FaceMissing,
    /// No edge is selected.
    #[error("no edge is selected")]
    NoEdge,
    /// A selected edge does not exist.
    #[error("a selected edge does not exist")]
    EdgeMissing,
    /// No vertex is selected.
    #[error("no vertex is selected")]
    NoVertex,
    /// A selected vertex does not exist.
    #[error("a selected vertex does not exist")]
    VertexMissing,
    /// Nothing at all is selected.
    #[error("nothing is selected")]
    Nothing,
}
