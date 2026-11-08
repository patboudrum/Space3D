//! The versioned project model: how a [`Scene`] is written to and read from JSON.
//!
//! The on-disk format is decoupled from the in-memory scene: it has its own plain structures
//! ([`SceneV1`], [`NodeV1`]), so refactoring the scene never silently changes saved files.
//! Layout of a file (pretty-printed JSON, UTF-8):
//!
//! ```json
//! { "format": "space3d-project", "version": 1, "app_version": "0.1.0",
//!   "scene": { "next_id": 3, "nodes": [ { "id": 0, "parent": null, ... } ] } }
//! ```
//!
//! Nodes are stored parent-first in display order, so children keep their order on reload.
//! Reading goes `text -> JSON value -> migrations (N -> N+1 ...) -> current structures -> Scene`;
//! a file that is not a project, too old (below [`MIN_SUPPORTED_VERSION`]), written by a newer
//! Space3D, or inconsistent is rejected with a [`ProjectError`] and never half-loaded.

use glam::{DQuat, DVec3};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

use crate::primitive::PrimitiveKind;
use crate::scene::{Node, NodeId, NodeKind, Scene, Transform};

/// Value of the `format` field of every project file.
pub const PROJECT_FORMAT: &str = "space3d-project";
/// Version written by this build.
pub const PROJECT_VERSION: u32 = 1;
/// Oldest version this build can still read (older ones are rejected, see [`ProjectError::TooOld`]).
pub const MIN_SUPPORTED_VERSION: u32 = 1;

/// Why a project could not be read or written.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ProjectError {
    /// The text is not valid JSON, or does not have the expected structure.
    #[error("malformed project file: {0}")]
    Malformed(String),
    /// Valid JSON, but not a Space3D project (wrong or missing `format`).
    #[error("not a Space3D project file")]
    NotAProject,
    /// The `version` field is missing or not a positive integer.
    #[error("project file has no valid version")]
    MissingVersion,
    /// The file predates the oldest format this build can migrate.
    #[error("project format version {found} is too old (oldest supported: {min})")]
    TooOld {
        /// Version found in the file.
        found: u32,
        /// Oldest supported version.
        min: u32,
    },
    /// The file was written by a newer Space3D.
    #[error("project format version {found} is newer than this build supports ({current})")]
    TooNew {
        /// Version found in the file.
        found: u32,
        /// Version this build writes.
        current: u32,
    },
    /// A migration step failed.
    #[error("cannot upgrade project from version {from}: {reason}")]
    Migration {
        /// Version the failing step started from.
        from: u32,
        /// What went wrong.
        reason: String,
    },
    /// The content is inconsistent (duplicate ids, dangling parent, unknown node kind...).
    #[error("invalid project content: {0}")]
    Invalid(String),
    /// The scene holds a value JSON cannot represent (NaN or infinity).
    #[error("node {0} has a non-finite number in its transform")]
    NonFinite(u64),
}

/// Upgrades a document in place from version `N` to `N + 1`.
type Migration = fn(&mut Value) -> Result<(), String>;

/// `MIGRATIONS[i]` upgrades version `MIN_SUPPORTED_VERSION + i` to the next one.
/// Empty while the format is at its first version; add one function per format change.
const MIGRATIONS: &[Migration] = &[];

#[derive(Serialize, Deserialize)]
struct File {
    format: String,
    version: u32,
    #[serde(default)]
    app_version: String,
    scene: SceneV1,
}

#[derive(Serialize, Deserialize)]
struct SceneV1 {
    next_id: u64,
    nodes: Vec<NodeV1>,
}

#[derive(Serialize, Deserialize)]
struct NodeV1 {
    id: u64,
    parent: Option<u64>,
    name: String,
    kind: String,
    translation: [f64; 3],
    /// Quaternion `[x, y, z, w]`.
    rotation: [f64; 4],
    scale: [f64; 3],
}

fn kind_name(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Group => "group",
        NodeKind::Mesh(primitive) => primitive.id(),
    }
}

fn parse_kind(name: &str) -> Result<NodeKind, ProjectError> {
    if name == "group" {
        return Ok(NodeKind::Group);
    }
    PrimitiveKind::from_id(name)
        .map(NodeKind::Mesh)
        .ok_or_else(|| ProjectError::Invalid(format!("unknown node kind `{name}`")))
}

/// Serialises a scene to the current project format.
pub fn scene_to_json(scene: &Scene) -> Result<String, ProjectError> {
    let mut nodes = Vec::with_capacity(scene.len());
    for (id, _) in scene.walk() {
        let node = scene.node(id).ok_or(ProjectError::Invalid(format!(
            "node {} vanished while saving",
            id.raw()
        )))?;
        let t = node.transform;
        let numbers = [
            t.translation.to_array().as_slice(),
            t.rotation.to_array().as_slice(),
            t.scale.to_array().as_slice(),
        ]
        .concat();
        if numbers.iter().any(|n| !n.is_finite()) {
            return Err(ProjectError::NonFinite(id.raw()));
        }
        nodes.push(NodeV1 {
            id: id.raw(),
            parent: node.parent.map(NodeId::raw),
            name: node.name.clone(),
            kind: kind_name(node.kind).to_owned(),
            translation: t.translation.to_array(),
            rotation: t.rotation.to_array(),
            scale: t.scale.to_array(),
        });
    }
    let file = File {
        format: PROJECT_FORMAT.to_owned(),
        version: PROJECT_VERSION,
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        scene: SceneV1 {
            next_id: scene.next_id(),
            nodes,
        },
    };
    let mut text =
        serde_json::to_string_pretty(&file).map_err(|e| ProjectError::Malformed(e.to_string()))?;
    text.push('\n');
    Ok(text)
}

/// Parses a project file, migrating it to the current format first.
pub fn scene_from_json(text: &str) -> Result<Scene, ProjectError> {
    let mut doc: Value =
        serde_json::from_str(text).map_err(|e| ProjectError::Malformed(e.to_string()))?;
    migrate(&mut doc, PROJECT_VERSION, MIN_SUPPORTED_VERSION, MIGRATIONS)?;
    let file: File =
        serde_json::from_value(doc).map_err(|e| ProjectError::Malformed(e.to_string()))?;
    build_scene(file.scene)
}

/// Checks `format` / `version` and applies the migration steps leading to `current`.
fn migrate(
    doc: &mut Value,
    current: u32,
    min: u32,
    steps: &[Migration],
) -> Result<(), ProjectError> {
    if doc.get("format").and_then(Value::as_str) != Some(PROJECT_FORMAT) {
        return Err(ProjectError::NotAProject);
    }
    let found = doc
        .get("version")
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .filter(|&v| v > 0)
        .ok_or(ProjectError::MissingVersion)?;
    if found < min {
        return Err(ProjectError::TooOld { found, min });
    }
    if found > current {
        return Err(ProjectError::TooNew { found, current });
    }
    for version in found..current {
        let step = steps
            .get((version - min) as usize)
            .ok_or_else(|| ProjectError::Migration {
                from: version,
                reason: "no migration registered".to_owned(),
            })?;
        step(doc).map_err(|reason| ProjectError::Migration {
            from: version,
            reason,
        })?;
        doc["version"] = Value::from(version + 1);
    }
    Ok(())
}

fn build_scene(data: SceneV1) -> Result<Scene, ProjectError> {
    let mut scene = Scene::new();
    for n in data.nodes {
        let numbers = [&n.translation[..], &n.rotation[..], &n.scale[..]].concat();
        if numbers.iter().any(|v| !v.is_finite()) {
            return Err(ProjectError::Invalid(format!(
                "node {} has a non-finite transform",
                n.id
            )));
        }
        let rotation = DQuat::from_array(n.rotation);
        if rotation.length_squared() < 1e-12 {
            return Err(ProjectError::Invalid(format!(
                "node {} has a null rotation",
                n.id
            )));
        }
        let mut node = Node::new(NodeId::from_raw(n.id), n.name, parse_kind(&n.kind)?);
        node.transform = Transform {
            translation: DVec3::from_array(n.translation),
            rotation,
            scale: DVec3::from_array(n.scale),
        };
        // Parents must come first; appending keeps the stored child order.
        scene
            .insert_subtree(n.parent.map(NodeId::from_raw), usize::MAX, vec![node])
            .map_err(|e| ProjectError::Invalid(e.to_string()))?;
    }
    scene.raise_next_id(data.next_id);
    Ok(scene)
}

#[cfg(test)]
mod tests;
