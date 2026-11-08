//! Scene graph, command system (undo/redo), versioned project model.
//!
//! Headless by design (no UI or windowing dependency). Scene edits are only possible through
//! [`Command`]s executed by a [`History`]; reading goes through [`Scene`].

mod command;
mod commands;
mod scene;

pub use command::{Command, DEFAULT_MAX_DEPTH, History};
pub use commands::{AddNode, RemoveNode, RenameNode, ReparentNode, SetTransform};
pub use scene::{Node, NodeId, NodeKind, Scene, SceneError, Subtree, Transform};
