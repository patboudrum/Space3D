//! The scene graph: a tree of named nodes stored in an arena keyed by stable ids.
//!
//! Reading is public; mutation is `pub(crate)` so that every edit goes through an undo-able
//! [`Command`](crate::Command). Iteration order is deterministic (`BTreeMap`, ordered child lists).

use std::collections::BTreeMap;

use glam::{DMat3, DMat4, DVec3};

use space3d_mesh::Axis;
use space3d_spacekit::{AoParams, FogParams, LensParams, PostParams, ShadowParams, WorldParams};

use crate::image_library::{ImageId, SceneImage};
use crate::material::{Material, MaterialId};

#[path = "scene_bounds.rs"]
mod bounds;
#[path = "scene_error.rs"]
mod error;
#[path = "scene_extract.rs"]
mod extract;
#[path = "scene_node.rs"]
mod node;

pub use error::SceneError;
pub use node::{Node, NodeKind, Transform};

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
