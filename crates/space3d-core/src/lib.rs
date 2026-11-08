//! Scene graph, command system (undo/redo), versioned project model.
//!
//! Headless by design (no UI or windowing dependency). Scene edits are only possible through
//! [`Command`]s executed by a [`History`]; reading goes through [`Scene`].

mod command;
mod commands;
mod project;
mod scene;

pub use command::{Command, DEFAULT_MAX_DEPTH, History};
pub use commands::{AddNode, RemoveNode, RenameNode, ReparentNode, SetTransform};
pub use project::{
    MIN_SUPPORTED_VERSION, PROJECT_FORMAT, PROJECT_VERSION, ProjectError, scene_from_json,
    scene_to_json,
};
pub use scene::{Node, NodeId, NodeKind, Scene, SceneError, Subtree, Transform};
