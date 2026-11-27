//! Why a scene edit failed.

use thiserror::Error;

use space3d_mesh::MeshError;

use super::NodeId;
use crate::boolean_error::{BooleanRefusal, SelectionError};

/// Why a scene edit failed. Edits are atomic: on error the scene is unchanged.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SceneError {
    /// The node does not exist (any more).
    #[error("node {} not found", .0.raw())]
    NotFound(NodeId),
    /// A node with this id already exists.
    #[error("node {} already exists", .0.raw())]
    DuplicateId(NodeId),
    /// The move would make a node its own ancestor.
    #[error("cannot move node {} below itself", .0.raw())]
    Cycle(NodeId),
    /// The command was undone before it was applied.
    #[error("command was not applied")]
    NotApplied,
    /// The node is not a mesh, so it has no mesh to edit.
    #[error("node {} is not a mesh", .0.raw())]
    NotAMesh(NodeId),
    /// The world parameters are out of range (message from the check).
    #[error("invalid world: {0}")]
    InvalidWorld(String),
    /// The planet parameters are out of range (message from the check).
    #[error("invalid planet: {0}")]
    InvalidPlanet(String),
    /// The node is not a planet, so it has no planet to edit.
    #[error("node {} is not a planet", .0.raw())]
    NotAPlanet(NodeId),
    /// The star parameters are out of range (message from the check).
    #[error("invalid star: {0}")]
    InvalidStar(String),
    /// The node is not a star, so it has no star to edit.
    #[error("node {} is not a star", .0.raw())]
    NotAStar(NodeId),
    /// The light parameters are out of range, or the node cannot be a light (message).
    #[error("invalid light: {0}")]
    InvalidLight(String),
    /// The node is not a light, so it has no light to edit.
    #[error("node {} is not a light", .0.raw())]
    NotALight(NodeId),
    /// The volume parameters are out of range, or the node cannot be a volume (message).
    #[error("invalid volume: {0}")]
    InvalidVolume(String),
    /// The node is not a volume, so it has no volume to edit.
    #[error("node {} is not a volume", .0.raw())]
    NotAVolume(NodeId),
    /// The lens parameters are out of range (message from the check).
    #[error("invalid lens: {0}")]
    InvalidLens(String),
    /// The fog parameters are out of range (message from the check).
    #[error("invalid fog: {0}")]
    InvalidFog(String),
    /// The shadow parameters are out of range (message from the check).
    #[error("invalid shadows: {0}")]
    InvalidShadows(String),
    /// The ambient occlusion parameters are out of range (message from the check).
    #[error("invalid ambient occlusion: {0}")]
    InvalidAo(String),
    /// The post-processing parameters are out of range (message from the check).
    #[error("invalid post-processing: {0}")]
    InvalidPost(String),
    /// The compositing graph is not a usable document (message from the check).
    #[error("invalid compositing graph: {0}")]
    InvalidCompositing(String),
    /// The material does not exist (any more).
    #[error("material {0} not found")]
    MaterialNotFound(u32),
    /// The image does not exist (any more).
    #[error("image {0} not found")]
    ImageNotFound(u32),
    /// A material has a value out of range, or the library is full.
    #[error("invalid material: {0}")]
    InvalidMaterial(String),
    /// The selection given to a mesh edit is empty or names an element that does not exist.
    #[error("{0}")]
    Selection(SelectionError),
    /// A stack has no enabled modifier to apply.
    #[error("no enabled modifier to apply")]
    NoModifierToApply,
    /// An import holds more nodes than the scene accepts.
    #[error("the model has {count} nodes (the limit is {limit})")]
    TooManyNodes {
        /// Nodes in the model.
        count: usize,
        /// Largest accepted number.
        limit: usize,
    },
    /// The node was not made by a generator, so it has no recipe to change.
    #[error("node {} does not come from a generator", .0.raw())]
    NotGenerated(NodeId),
    /// A boolean was refused (see [`BooleanRefusal`]).
    #[error("{0}")]
    Boolean(BooleanRefusal),
    /// The mesh engine failed on a computation done for an edit (a boolean, for instance).
    #[error("mesh edit failed: {0}")]
    Mesh(MeshError),
    /// A modifier of a stack cannot be applied (`index` is 0-based).
    #[error("modifier {}: {error}", .index + 1)]
    Modifier {
        /// Position of the modifier in the stack.
        index: usize,
        /// What went wrong.
        error: MeshError,
    },
    /// A generator refused its recipe or failed (message from the generator).
    #[error("generation failed: {0}")]
    Generation(String),
    /// The parent / child links disagree (a bug, reported instead of panicking).
    #[error("scene links around node {} are inconsistent", .0.raw())]
    Inconsistent(NodeId),
}
