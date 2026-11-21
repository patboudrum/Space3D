//! The scene graph: a tree of named nodes stored in an arena keyed by stable ids.
//!
//! Reading is public; mutation is `pub(crate)` so that every edit goes through an undo-able
//! [`Command`](crate::Command). Iteration order is deterministic (`BTreeMap`, ordered child lists).

use std::collections::BTreeMap;

use glam::{DMat3, DMat4, DQuat, DVec3};
use thiserror::Error;

use space3d_gen::{Recipe, Surface};
use space3d_mesh::{Axis, HalfEdgeMesh, MeshError, Modifier};
use space3d_spacekit::{
    AoParams, FogParams, LensParams, LightParams, PlanetParams, PostParams, ShadowParams,
    StarParams, VolumeParams, WorldParams,
};

use crate::boolean_error::{BooleanRefusal, SelectionError};
use crate::image_library::{ImageId, SceneImage};
use crate::material::{Material, MaterialId};
use crate::modifiers::{Evaluated, evaluate_modifiers};

use crate::primitive::PrimitiveKind;
use crate::shared_mesh::SharedMesh;

#[path = "scene_bounds.rs"]
mod bounds;
#[path = "scene_extract.rs"]
mod extract;

/// Stable identifier of a node. Ids are never reused within a scene, so a command that
/// refers to a node stays valid across undo / redo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(u64);

impl NodeId {
    /// The raw numeric value (for serialisation and display).
    pub fn raw(self) -> u64 {
        self.0
    }

    /// Rebuilds an id read from a project file.
    pub(crate) fn from_raw(raw: u64) -> Self {
        Self(raw)
    }
}

/// What a node is. Lights and cameras join later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NodeKind {
    /// Pure container (an "empty").
    Group,
    /// A primitive mesh.
    Mesh(PrimitiveKind),
}

/// Local transform of a node relative to its parent (f64 on the CPU, see CLAUDE.md).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    /// Position in the parent's space.
    pub translation: DVec3,
    /// Orientation.
    pub rotation: DQuat,
    /// Non-uniform scale.
    pub scale: DVec3,
}

impl Transform {
    /// No translation, no rotation, unit scale.
    pub const IDENTITY: Transform = Transform {
        translation: DVec3::ZERO,
        rotation: DQuat::IDENTITY,
        scale: DVec3::ONE,
    };

    /// The identity transform moved to `translation`.
    pub fn from_translation(translation: DVec3) -> Self {
        Self {
            translation,
            ..Self::IDENTITY
        }
    }

    /// The equivalent 4x4 matrix.
    pub fn matrix(&self) -> DMat4 {
        DMat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }
}

impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

/// One node of the scene graph.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// Stable identifier.
    pub id: NodeId,
    /// Display name (not required to be unique).
    pub name: String,
    /// What the node is.
    pub kind: NodeKind,
    /// Local transform.
    pub transform: Transform,
    /// Parent node, `None` for a root.
    pub parent: Option<NodeId>,
    /// Children, in display order.
    pub children: Vec<NodeId>,
    /// The edited mesh of a mesh node; `None` while it is still its untouched primitive.
    pub edited: Option<SharedMesh>,
    /// Non-destructive modifiers applied, in order, on top of the base mesh.
    pub modifiers: Vec<Modifier>,
    /// The base mesh run through `modifiers` (`None` while no modifier is enabled). Kept in sync
    /// by the commands that change the mesh or the stack.
    pub evaluated: Option<Evaluated>,
    /// Material of the whole object (`None` = the default look).
    pub material: Option<MaterialId>,
    /// Per-face overrides of `material`, keyed by face of the **base** mesh. Faces that no longer
    /// exist after an edit are simply ignored.
    pub face_materials: BTreeMap<u32, MaterialId>,
    /// How the base mesh was generated, if it still is the output of a generator. Editing the
    /// mesh by hand (or a boolean) detaches it: the recipe would no longer describe the mesh.
    pub generator: Option<Recipe>,
    /// Material the generator's surface labels turned into, as chosen when the object was
    /// generated. Objects drawn apart from their mesh (a city's buildings) look their materials
    /// up here; renaming a material does not break the link.
    pub surface_materials: Vec<(Surface, MaterialId)>,
    /// Set on a sphere node that is a procedural planet: the viewport draws the planet instead of
    /// the mesh (which stays the sphere that selection and the gizmo use). The radius is the
    /// node's scale.
    pub planet: Option<PlanetParams>,
    /// Set on a sphere node that is a star: the viewport draws a glowing sphere with its lens
    /// flare instead of the mesh. The radius is the node's scale. Never set with `planet`.
    pub star: Option<StarParams>,
    /// Set on a group node that is a light: its position and aim (local `-Z`) come from the
    /// node's transform. Only groups can be lights.
    pub light: Option<LightParams>,
    /// Set on a group node that is a local volume of haze: the node's transform places and
    /// scales the unit shape. Only groups can be volumes; never set with `light`.
    pub volume: Option<VolumeParams>,
}

impl Node {
    /// A detached node without children.
    pub fn new(id: NodeId, name: impl Into<String>, kind: NodeKind) -> Self {
        Self {
            id,
            name: name.into(),
            kind,
            transform: Transform::IDENTITY,
            parent: None,
            children: Vec::new(),
            edited: None,
            modifiers: Vec::new(),
            evaluated: None,
            material: None,
            face_materials: BTreeMap::new(),
            generator: None,
            surface_materials: Vec::new(),
            planet: None,
            star: None,
            light: None,
            volume: None,
        }
    }

    /// The material shown on face `base_face` of the base mesh: its override, else the object's.
    pub fn material_of_face(&self, base_face: u32) -> Option<MaterialId> {
        self.face_materials
            .get(&base_face)
            .copied()
            .or(self.material)
    }

    /// The mesh to draw and pick: the base mesh run through the modifiers. `None` for non-meshes.
    pub fn shared_mesh(&self) -> Option<&SharedMesh> {
        match &self.evaluated {
            Some(evaluated) => Some(&evaluated.mesh),
            None => self.base_shared_mesh(),
        }
    }

    /// The mesh that operators and gizmos edit: the edited one, else the primitive's, before any
    /// modifier. `None` for non-meshes.
    pub fn base_shared_mesh(&self) -> Option<&SharedMesh> {
        match self.kind {
            NodeKind::Mesh(primitive) => Some(self.edited.as_ref().unwrap_or(primitive.shared())),
            _ => None,
        }
    }

    /// Geometry to draw and pick (see [`Node::shared_mesh`]).
    pub fn mesh(&self) -> Option<&HalfEdgeMesh> {
        self.shared_mesh().map(SharedMesh::mesh)
    }

    /// Geometry that operators and gizmos edit (see [`Node::base_shared_mesh`]).
    pub fn base_mesh(&self) -> Option<&HalfEdgeMesh> {
        self.base_shared_mesh().map(SharedMesh::mesh)
    }

    /// Centre of a face of the base mesh in the node's local space (`None` if there is no such face).
    pub fn face_centroid(&self, face: u32) -> Option<DVec3> {
        let mesh = self.base_mesh()?;
        ((face as usize) < mesh.face_count())
            .then(|| mesh.face_centroid(space3d_mesh::FaceId::from_index(face as usize)))
    }

    /// Face of the base mesh behind face `face` of [`Node::mesh`]; `None` for a face no base face
    /// produced (what a boolean builds).
    pub fn base_face(&self, face: u32) -> Option<u32> {
        match &self.evaluated {
            Some(evaluated) => evaluated.base_face(face),
            None => Some(face),
        }
    }

    /// Face of [`Node::mesh`] that shows base face `face`, if it is shown at all.
    pub fn display_face(&self, face: u32) -> Option<u32> {
        match &self.evaluated {
            Some(evaluated) => evaluated.display_face(face),
            None => Some(face),
        }
    }

    /// Recomputes `evaluated` from the base mesh and the modifiers.
    pub(crate) fn refresh_evaluation(&mut self) {
        self.evaluated = self
            .base_mesh()
            .and_then(|base| evaluate_modifiers(base, &self.modifiers));
    }
}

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

/// A node together with all its descendants, detached from the scene (parent-first order).
#[derive(Debug, Clone, PartialEq)]
pub struct Subtree {
    nodes: Vec<Node>,
    parent: Option<NodeId>,
    index: usize,
}

/// A setting of how a scene is worked on, not part of its content: two scenes that differ only in
/// it are equal (a project loaded and the scene it was saved from).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Mode(pub(crate) bool);

impl PartialEq for Mode {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// The scene graph.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scene {
    nodes: BTreeMap<NodeId, Node>,
    roots: Vec<NodeId>,
    next_id: u64,
    /// The material library (see `material_commands.rs` for its accessors).
    pub(crate) materials: BTreeMap<MaterialId, Material>,
    pub(crate) next_material: u32,
    /// The image library (see `image_commands.rs`).
    pub(crate) images: BTreeMap<ImageId, SceneImage>,
    pub(crate) next_image: u32,
    /// The sky around the scene, which also lights it (see `world_command.rs`).
    pub(crate) world: WorldParams,
    /// The camera's lens (see `light_command.rs`).
    pub(crate) lens: LensParams,
    /// The fog (see `fog_command.rs`).
    pub(crate) fog: FogParams,
    /// The shadows (see `shadow_command.rs`).
    pub(crate) shadows: ShadowParams,
    /// The ambient occlusion (see `ao_command.rs`).
    pub(crate) ao: AoParams,
    /// The post-processing (see `post_command.rs`).
    pub(crate) post: PostParams,
    /// The compositing graph as an opaque JSON document (see `compositing_command.rs`).
    pub(crate) compositing: Option<serde_json::Value>,
    /// Booleans of modifier stacks are computed by workers (see `stack_job.rs`).
    pub(crate) deferred_booleans: Mode,
}

impl Scene {
    /// An empty scene.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of nodes.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// `true` if the scene has no node.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// `true` if `id` is in the scene.
    pub fn contains(&self, id: NodeId) -> bool {
        self.nodes.contains_key(&id)
    }

    /// The node with this id.
    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(&id)
    }

    /// Children of `parent` in order; `None` gives the roots. Unknown parent gives nothing.
    pub fn children(&self, parent: Option<NodeId>) -> &[NodeId] {
        match parent {
            None => &self.roots,
            Some(p) => self.nodes.get(&p).map_or(&[], |n| &n.children),
        }
    }

    /// `true` if `ancestor` is `node` itself or one of its ancestors.
    pub fn is_ancestor_or_self(&self, ancestor: NodeId, node: NodeId) -> bool {
        let mut current = Some(node);
        while let Some(id) = current {
            if id == ancestor {
                return true;
            }
            current = self.nodes.get(&id).and_then(|n| n.parent);
        }
        false
    }

    /// All nodes in depth-first pre-order with their depth (roots are depth 0).
    pub fn walk(&self) -> Vec<(NodeId, usize)> {
        let mut out = Vec::with_capacity(self.nodes.len());
        let mut stack: Vec<(NodeId, usize)> = self.roots.iter().rev().map(|&r| (r, 0)).collect();
        while let Some((id, depth)) = stack.pop() {
            out.push((id, depth));
            if let Some(node) = self.nodes.get(&id) {
                stack.extend(node.children.iter().rev().map(|&c| (c, depth + 1)));
            }
        }
        out
    }

    /// Local-to-world matrix of a node (product of the transforms from the root).
    pub fn world_matrix(&self, id: NodeId) -> Option<DMat4> {
        let node = self.nodes.get(&id)?;
        let local = node.transform.matrix();
        match node.parent {
            Some(p) => Some(self.world_matrix(p)? * local),
            None => Some(local),
        }
    }

    /// The origin of node `other` expressed in the local space of node `node` (where `node`'s
    /// mesh lives): what a mirror around another object needs. `None` if either node is unknown
    /// or `node`'s scale makes its transform non-invertible.
    pub fn origin_in_local_space(&self, node: NodeId, other: NodeId) -> Option<DVec3> {
        let to_local = self.world_matrix(node)?.inverse();
        let local = to_local.transform_point3(self.world_matrix(other)?.w_axis.truncate());
        local.is_finite().then_some(local)
    }

    /// The plane through the origin of node `other` and perpendicular to its local `axis`,
    /// expressed in the local space of node `node`: `(unit normal, distance from the local
    /// origin along it)`. The normal follows the plane (inverse-transpose rule), so it stays
    /// right under a non-uniform scale. `None` if a node is unknown, `node`'s transform is not
    /// invertible, or `other`'s axis collapses.
    pub fn plane_in_local_space(
        &self,
        node: NodeId,
        other: NodeId,
        axis: Axis,
    ) -> Option<(DVec3, f64)> {
        Self::plane_between(self.world_matrix(node)?, self.world_matrix(other)?, axis)
    }

    /// [`Scene::plane_in_local_space`] from the two world matrices (`to_world` of the mirrored
    /// node, `other_world` of the followed object), so a live preview can pass matrices that are
    /// not in the scene yet.
    pub fn plane_between(to_world: DMat4, other_world: DMat4, axis: Axis) -> Option<(DVec3, f64)> {
        let world_normal = other_world.transform_vector3(axis.unit());
        let normal = (DMat3::from_mat4(to_world).transpose() * world_normal).try_normalize()?;
        let origin = to_world
            .inverse()
            .transform_point3(other_world.w_axis.truncate());
        let distance = normal.dot(origin);
        (normal.is_finite() && distance.is_finite()).then_some((normal, distance))
    }

    /// Reserves a fresh id. Ids are never reused, so calling this without using the id is harmless.
    pub fn allocate_id(&mut self) -> NodeId {
        let id = NodeId(self.next_id);
        self.next_id += 1;
        id
    }

    /// The next id that [`Scene::allocate_id`] will hand out (saved so ids stay unique after a reload).
    pub(crate) fn next_id(&self) -> u64 {
        self.next_id
    }

    /// Makes sure future ids are at least `next_id` (restoring the counter of a saved scene).
    pub(crate) fn raise_next_id(&mut self, next_id: u64) {
        self.next_id = self.next_id.max(next_id);
    }

    pub(crate) fn node_mut(&mut self, id: NodeId) -> Result<&mut Node, SceneError> {
        self.nodes.get_mut(&id).ok_or(SceneError::NotFound(id))
    }

    fn siblings_mut(&mut self, parent: Option<NodeId>) -> Result<&mut Vec<NodeId>, SceneError> {
        match parent {
            None => Ok(&mut self.roots),
            Some(p) => self
                .nodes
                .get_mut(&p)
                .map(|n| &mut n.children)
                .ok_or(SceneError::NotFound(p)),
        }
    }

    /// Inserts a detached subtree under `parent` at `index` (clamped to the child count).
    pub(crate) fn insert_subtree(
        &mut self,
        parent: Option<NodeId>,
        index: usize,
        mut nodes: Vec<Node>,
    ) -> Result<(), SceneError> {
        if let Some(dup) = nodes.iter().find(|n| self.nodes.contains_key(&n.id)) {
            return Err(SceneError::DuplicateId(dup.id));
        }
        let Some(top) = nodes.first_mut() else {
            return Ok(());
        };
        top.parent = parent;
        let top_id = top.id;
        let siblings = self.siblings_mut(parent)?;
        siblings.insert(index.min(siblings.len()), top_id);
        for node in nodes {
            self.next_id = self.next_id.max(node.id.0 + 1);
            self.nodes.insert(node.id, node);
        }
        Ok(())
    }

    /// Detaches a node and its descendants, remembering where it was.
    pub(crate) fn remove_subtree(&mut self, id: NodeId) -> Result<Subtree, SceneError> {
        let parent = self.nodes.get(&id).ok_or(SceneError::NotFound(id))?.parent;
        let siblings = self.siblings_mut(parent)?;
        let index = siblings
            .iter()
            .position(|&c| c == id)
            .ok_or(SceneError::Inconsistent(id))?;
        siblings.remove(index);

        let mut ids = Vec::new();
        let mut stack = vec![id];
        while let Some(current) = stack.pop() {
            ids.push(current);
            if let Some(node) = self.nodes.get(&current) {
                stack.extend(node.children.iter().rev());
            }
        }
        let nodes = ids
            .into_iter()
            .filter_map(|i| self.nodes.remove(&i))
            .collect();
        Ok(Subtree {
            nodes,
            parent,
            index,
        })
    }

    /// Puts a subtree back where [`Scene::remove_subtree`] took it from.
    pub(crate) fn restore_subtree(&mut self, subtree: &Subtree) -> Result<(), SceneError> {
        self.insert_subtree(subtree.parent, subtree.index, subtree.nodes.clone())
    }

    /// Moves a node under `new_parent` at `index`; returns its previous `(parent, index)`.
    pub(crate) fn move_node(
        &mut self,
        id: NodeId,
        new_parent: Option<NodeId>,
        index: usize,
    ) -> Result<(Option<NodeId>, usize), SceneError> {
        let old_parent = self.nodes.get(&id).ok_or(SceneError::NotFound(id))?.parent;
        if let Some(p) = new_parent {
            if !self.contains(p) {
                return Err(SceneError::NotFound(p));
            }
            if self.is_ancestor_or_self(id, p) {
                return Err(SceneError::Cycle(id));
            }
        }
        let old_siblings = self.siblings_mut(old_parent)?;
        let old_index = old_siblings
            .iter()
            .position(|&c| c == id)
            .ok_or(SceneError::Inconsistent(id))?;
        old_siblings.remove(old_index);
        let siblings = self.siblings_mut(new_parent)?;
        siblings.insert(index.min(siblings.len()), id);
        self.node_mut(id)?.parent = new_parent;
        Ok((old_parent, old_index))
    }
}

impl Subtree {
    /// Id of the top node of the subtree.
    pub fn top(&self) -> Option<NodeId> {
        self.nodes.first().map(|n| n.id)
    }
}
