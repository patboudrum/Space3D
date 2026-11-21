//! The versioned project model: how a [`Scene`] is written to and read from JSON.
//!
//! The on-disk format is decoupled from the in-memory scene: it has its own plain structures
//! ([`SceneDoc`], [`NodeDoc`]), so refactoring the scene never silently changes saved files.
//! Layout of a file (pretty-printed JSON, UTF-8):
//!
//! ```json
//! { "format": "space3d-project", "version": 20, "app_version": "0.1.0",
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

use space3d_gen::Recipe;

use self::image_doc::ImageDoc;
use self::material_doc::MaterialDoc;
use self::migrations::{MIGRATIONS, Migration};
use self::modifier_doc::ModifierDoc;
use crate::material::MaterialId;
use crate::primitive::PrimitiveKind;
use crate::scene::{Node, NodeId, NodeKind, Scene, Transform};

/// Value of the `format` field of every project file.
pub const PROJECT_FORMAT: &str = "space3d-project";
/// Version written by this build.
pub const PROJECT_VERSION: u32 = 31;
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
    #[error("node {0} has a non-finite number in its transform or mesh")]
    NonFinite(u64),
}

#[derive(Serialize, Deserialize)]
struct File {
    format: String,
    version: u32,
    #[serde(default)]
    app_version: String,
    scene: SceneDoc,
}

#[derive(Serialize, Deserialize)]
struct SceneDoc {
    next_id: u64,
    nodes: Vec<NodeDoc>,
    /// Meshes used by several nodes, stored once; nodes point at them with `mesh_ref` (format
    /// version 29). Absent when no mesh is shared.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    meshes: Vec<MeshDoc>,
    /// The material library, absent when empty (format version 4).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    materials: Vec<MaterialDoc>,
    #[serde(default, skip_serializing_if = "is_zero")]
    next_material: u32,
    /// The image library, absent when empty (format version 31).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    images: Vec<ImageDoc>,
    #[serde(default, skip_serializing_if = "is_zero")]
    next_image: u32,
    /// Starfield and nebula (format version 7).
    #[serde(default)]
    world: WorldDoc,
    /// Camera lens (format version 15).
    #[serde(default)]
    lens: LensDoc,
    /// Fog (format version 16).
    #[serde(default)]
    fog: FogDoc,
    /// Shadows (format version 17).
    #[serde(default)]
    shadows: ShadowDoc,
    /// Ambient occlusion (format version 18).
    #[serde(default)]
    ao: AoDoc,
    /// Post-processing (format version 19).
    #[serde(default)]
    post: PostDoc,
    /// The compositing graph, absent while it is the starting one (format version 21). The scene
    /// keeps it opaque: `space3d-compositor` validates it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    compositing: Option<Value>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

#[derive(Serialize, Deserialize)]
struct NodeDoc {
    id: u64,
    parent: Option<u64>,
    name: String,
    kind: String,
    translation: [f64; 3],
    /// Quaternion `[x, y, z, w]`.
    rotation: [f64; 4],
    scale: [f64; 3],
    /// Edited mesh, absent while the node is still its untouched primitive (format version 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mesh: Option<MeshDoc>,
    /// Slot in [`SceneDoc::meshes`] of a mesh shared with other nodes, instead of `mesh` (format
    /// version 29).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mesh_ref: Option<u32>,
    /// Modifier stack, absent when empty (format version 3).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    modifiers: Vec<ModifierDoc>,
    /// Material of the whole object, by id (format version 4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    material: Option<u32>,
    /// Per-face material overrides as `[face of the base mesh, material id]` pairs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    face_materials: Vec<[u32; 2]>,
    /// How the mesh was generated (format version 5); the mesh itself is stored in `mesh`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    generator: Option<Recipe>,
    /// Materials the generator's surface labels turned into (format version 6).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    surface_materials: Vec<SurfaceDoc>,
    /// A procedural planet on a sphere node (format version 8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    planet: Option<PlanetDoc>,
    /// A star on a sphere node (format version 11).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    star: Option<StarDoc>,
    /// A light on a group node (format version 15).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    light: Option<LightDoc>,
    /// A local volume of haze on a group node (format version 20).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    volume: Option<VolumeDoc>,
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
    let mut meshes = MeshWriter::new(scene);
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
        let mesh_finite = node
            .edited
            .as_ref()
            .is_none_or(|m| m.positions().iter().all(|p| p.is_finite()));
        if numbers.iter().any(|n| !n.is_finite())
            || !mesh_finite
            || !modifier_doc::all_finite(&node.modifiers)
        {
            return Err(ProjectError::NonFinite(id.raw()));
        }
        let placed = meshes.place(node.edited.as_ref());
        nodes.push(NodeDoc {
            id: id.raw(),
            parent: node.parent.map(NodeId::raw),
            name: node.name.clone(),
            kind: kind_name(node.kind).to_owned(),
            translation: t.translation.to_array(),
            rotation: t.rotation.to_array(),
            scale: t.scale.to_array(),
            mesh: placed.inline,
            mesh_ref: placed.slot,
            modifiers: node
                .modifiers
                .iter()
                .map(ModifierDoc::from_modifier)
                .collect(),
            material: node.material.map(MaterialId::raw),
            face_materials: node
                .face_materials
                .iter()
                .map(|(&face, id)| [face, id.raw()])
                .collect(),
            generator: node.generator.clone(),
            surface_materials: surface_doc::to_doc(&node.surface_materials),
            planet: node.planet.as_ref().map(PlanetDoc::from_planet),
            star: node.star.as_ref().map(StarDoc::from_star),
            light: node.light.as_ref().map(LightDoc::from_light),
            volume: node.volume.as_ref().map(VolumeDoc::from_volume),
        });
    }
    let file = File {
        format: PROJECT_FORMAT.to_owned(),
        version: PROJECT_VERSION,
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        scene: SceneDoc {
            next_id: scene.next_id(),
            nodes,
            meshes: meshes.into_library(),
            materials: MaterialDoc::all(scene)?,
            next_material: scene.next_material,
            images: ImageDoc::all(scene)?,
            next_image: scene.next_image,
            world: WorldDoc::from_world(&scene.world),
            lens: LensDoc::from_lens(&scene.lens),
            fog: FogDoc::from_fog(&scene.fog),
            shadows: ShadowDoc::from_shadows(&scene.shadows),
            ao: AoDoc::from_ao(&scene.ao),
            post: PostDoc::from_post(&scene.post),
            compositing: scene.compositing.clone(),
        },
    };
    let mut text =
        serde_json::to_string_pretty(&file).map_err(|e| ProjectError::Malformed(e.to_string()))?;
    text.push('\n');
    Ok(text)
}

/// Parses a project file, migrating it to the current format first.
pub fn scene_from_json(text: &str) -> Result<Scene, ProjectError> {
    scene_from_json_with(text, false)
}

/// [`scene_from_json`] for a scene whose booleans are computed by workers (ADR-0146): the stacks
/// that hold one are shown without it and wait for [`Scene::next_stack_job`], so reading a file
/// never runs a boolean. The scene comes back in deferred mode.
pub fn scene_from_json_deferred(text: &str) -> Result<Scene, ProjectError> {
    scene_from_json_with(text, true)
}

fn scene_from_json_with(text: &str, deferred: bool) -> Result<Scene, ProjectError> {
    let mut doc: Value =
        serde_json::from_str(text).map_err(|e| ProjectError::Malformed(e.to_string()))?;
    migrate(&mut doc, PROJECT_VERSION, MIN_SUPPORTED_VERSION, MIGRATIONS)?;
    let file: File =
        serde_json::from_value(doc).map_err(|e| ProjectError::Malformed(e.to_string()))?;
    build_scene(file.scene, deferred)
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

fn build_scene(data: SceneDoc, deferred: bool) -> Result<Scene, ProjectError> {
    let mut scene = Scene::new();
    scene.set_deferred_booleans(deferred);
    if data.materials.len() > crate::material::MAX_MATERIALS {
        return Err(ProjectError::Invalid("too many materials".into()));
    }
    if data.images.len() > crate::image_library::MAX_IMAGES {
        return Err(ProjectError::Invalid("too many images".into()));
    }
    for doc in &data.images {
        let (id, image) = doc.to_image()?;
        if scene.images.insert(id, image).is_some() {
            return Err(ProjectError::Invalid(format!(
                "duplicate image id {}",
                id.raw()
            )));
        }
        scene.raise_next_image(id.raw().saturating_add(1));
    }
    scene.raise_next_image(data.next_image);
    for doc in &data.materials {
        let (id, material) = doc.to_material()?;
        if let Some(image) = material.base_map
            && !scene.images.contains_key(&image)
        {
            return Err(ProjectError::Invalid(format!(
                "material {} uses unknown image {}",
                id.raw(),
                image.raw()
            )));
        }
        if scene.materials.insert(id, material).is_some() {
            return Err(ProjectError::Invalid(format!(
                "duplicate material id {}",
                id.raw()
            )));
        }
        scene.raise_next_material(id.raw().saturating_add(1));
    }
    scene.raise_next_material(data.next_material);
    scene.world = data.world.to_world()?;
    scene.lens = data.lens.to_lens()?;
    scene.fog = data.fog.to_fog()?;
    scene.shadows = data.shadows.to_shadows()?;
    scene.ao = data.ao.to_ao()?;
    scene.post = data.post.to_post()?;
    if let Some(graph) = data.compositing {
        crate::compositing_command::check(&graph)
            .map_err(|e| ProjectError::Invalid(e.to_string()))?;
        scene.compositing = Some(graph);
    }
    let library = mesh_doc::load_library(&data.meshes)?;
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
        let kind = parse_kind(&n.kind)?;
        let mut node = Node::new(NodeId::from_raw(n.id), n.name.clone(), kind);
        if let Some(mesh) = mesh_doc::node_mesh(n.id, n.mesh.as_ref(), n.mesh_ref, &library)? {
            if !matches!(kind, NodeKind::Mesh(_)) {
                return Err(ProjectError::Invalid(format!(
                    "node {} has a mesh but is not a mesh node",
                    n.id
                )));
            }
            node.edited = Some(mesh);
        }
        if !n.modifiers.is_empty() {
            if !matches!(kind, NodeKind::Mesh(_)) {
                return Err(ProjectError::Invalid(format!(
                    "node {} has modifiers but is not a mesh node",
                    n.id
                )));
            }
            node.modifiers = n
                .modifiers
                .iter()
                .map(|m| m.to_modifier(n.id))
                .collect::<Result<_, _>>()?;
            // A modifier that cannot apply to the stored mesh is skipped, as after any edit.
            node.refresh_evaluation();
        }
        if let Some(recipe) = &n.generator {
            if node.edited.is_none() {
                return Err(ProjectError::Invalid(format!(
                    "node {} has a generator but no mesh",
                    n.id
                )));
            }
            // The stored mesh is kept as it is; the recipe must still be one this build knows.
            node.generator = Some(
                recipe
                    .validated()
                    .map_err(|e| ProjectError::Invalid(format!("node {}: {e}", n.id)))?,
            );
        }
        assign_materials(&scene, &mut node, &n)?;
        if !n.surface_materials.is_empty() {
            if node.generator.is_none() {
                return Err(ProjectError::Invalid(format!(
                    "node {} has surface materials but no generator",
                    n.id
                )));
            }
            node.surface_materials = surface_doc::from_doc(&scene, n.id, &n.surface_materials)?;
        }
        if let Some(doc) = &n.planet {
            if !matches!(kind, NodeKind::Mesh(PrimitiveKind::Sphere)) {
                return Err(ProjectError::Invalid(format!(
                    "node {} is a planet but not a sphere",
                    n.id
                )));
            }
            node.planet = Some(doc.to_planet(n.id)?);
        }
        if let Some(doc) = &n.star {
            if !matches!(kind, NodeKind::Mesh(PrimitiveKind::Sphere)) || n.planet.is_some() {
                return Err(ProjectError::Invalid(format!(
                    "node {} is a star but not a lone sphere",
                    n.id
                )));
            }
            node.star = Some(doc.to_star(n.id)?);
        }
        if let Some(doc) = &n.light {
            if kind != NodeKind::Group {
                return Err(ProjectError::Invalid(format!(
                    "node {} is a light but not a group",
                    n.id
                )));
            }
            node.light = Some(doc.to_light(n.id)?);
        }
        if let Some(doc) = &n.volume {
            if kind != NodeKind::Group || n.light.is_some() {
                return Err(ProjectError::Invalid(format!(
                    "node {} is a volume but not a lone group",
                    n.id
                )));
            }
            node.volume = Some(doc.to_volume(n.id)?);
        }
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
    scene.show_pending_booleans();
    scene.resolve_links();
    Ok(scene)
}

/// Restores the material references of a node, refusing unknown materials and non-mesh nodes.
fn assign_materials(scene: &Scene, node: &mut Node, doc: &NodeDoc) -> Result<(), ProjectError> {
    if doc.material.is_none() && doc.face_materials.is_empty() {
        return Ok(());
    }
    if !matches!(node.kind, NodeKind::Mesh(_)) {
        return Err(ProjectError::Invalid(format!(
            "node {} has a material but is not a mesh node",
            doc.id
        )));
    }
    let known = |raw: u32| {
        let id = MaterialId::from_raw(raw);
        scene.material(id).map(|_| id).ok_or_else(|| {
            ProjectError::Invalid(format!("node {} uses unknown material {raw}", doc.id))
        })
    };
    node.material = doc.material.map(known).transpose()?;
    for &[face, material] in &doc.face_materials {
        if node.face_materials.insert(face, known(material)?).is_some() {
            return Err(ProjectError::Invalid(format!(
                "node {} paints face {face} twice",
                doc.id
            )));
        }
    }
    Ok(())
}

mod ao_doc;
mod fog_doc;
mod image_doc;
mod light_doc;
mod material_doc;
mod mesh_doc;
mod migrations;
mod modifier_doc;
mod planet_doc;
mod post_doc;
mod shadow_doc;
mod star_doc;
mod surface_doc;
mod volume_doc;
mod world_doc;
use ao_doc::AoDoc;
use fog_doc::FogDoc;
use light_doc::{LensDoc, LightDoc};
use mesh_doc::{MeshDoc, MeshWriter};
use planet_doc::PlanetDoc;
use post_doc::PostDoc;
use shadow_doc::ShadowDoc;
use star_doc::StarDoc;
use surface_doc::SurfaceDoc;
use volume_doc::VolumeDoc;
use world_doc::WorldDoc;

#[cfg(test)]
mod tests;
