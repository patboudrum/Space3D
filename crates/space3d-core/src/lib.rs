//! Scene graph, command system (undo/redo), versioned project model.
//!
//! Headless by design (no UI or windowing dependency). Scene edits are only possible through
//! [`Command`]s executed by a [`History`]; reading goes through [`Scene`]. Mesh nodes reference
//! a [`PrimitiveKind`]; [`pick`] finds the mesh face under a world-space [`Ray`].

mod command;
mod commands;
mod pick;
mod primitive;
mod project;
mod scene;

pub use command::{Command, DEFAULT_MAX_DEPTH, History};
pub use commands::{AddNode, RemoveNode, RenameNode, ReparentNode, SetTransform};
pub use pick::{Pick, Ray, pick};
pub use primitive::PrimitiveKind;
pub use project::{
    MIN_SUPPORTED_VERSION, PROJECT_FORMAT, PROJECT_VERSION, ProjectError, scene_from_json,
    scene_to_json,
};
pub use scene::{Node, NodeId, NodeKind, Scene, SceneError, Subtree, Transform};
