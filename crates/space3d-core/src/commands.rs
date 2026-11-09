//! The built-in scene commands.

use crate::command::Command;
use crate::scene::{Node, NodeId, NodeKind, Scene, SceneError, Subtree, Transform};
use crate::shared_mesh::SharedMesh;

/// Creates a node (id reserved beforehand with [`Scene::allocate_id`] so the caller knows it).
#[derive(Debug, Clone)]
pub struct AddNode {
    id: NodeId,
    name: String,
    kind: NodeKind,
    transform: Transform,
    parent: Option<NodeId>,
}

impl AddNode {
    /// A new root node.
    pub fn new(id: NodeId, name: impl Into<String>, kind: NodeKind) -> Self {
        Self {
            id,
            name: name.into(),
            kind,
            transform: Transform::IDENTITY,
            parent: None,
        }
    }

    /// Creates the node as the last child of `parent` instead of a root.
    pub fn under(mut self, parent: Option<NodeId>) -> Self {
        self.parent = parent;
        self
    }

    /// Gives the node an initial local transform.
    pub fn with_transform(mut self, transform: Transform) -> Self {
        self.transform = transform;
        self
    }
}

impl Command for AddNode {
    fn label_key(&self) -> &'static str {
        "scene.add_node"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let mut node = Node::new(self.id, self.name.clone(), self.kind);
        node.transform = self.transform;
        scene.insert_subtree(self.parent, usize::MAX, vec![node])
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        scene.remove_subtree(self.id).map(drop)
    }
}

/// Deletes a node and all its descendants.
#[derive(Debug, Clone)]
pub struct RemoveNode {
    id: NodeId,
    removed: Option<Subtree>,
}

impl RemoveNode {
    /// Deletes `id` (and its subtree).
    pub fn new(id: NodeId) -> Self {
        Self { id, removed: None }
    }
}

impl Command for RemoveNode {
    fn label_key(&self) -> &'static str {
        "scene.remove_node"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        self.removed = Some(scene.remove_subtree(self.id)?);
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let subtree = self.removed.as_ref().ok_or(SceneError::NotApplied)?;
        scene.restore_subtree(subtree)
    }
}

/// Renames a node.
#[derive(Debug, Clone)]
pub struct RenameNode {
    id: NodeId,
    new_name: String,
    old_name: Option<String>,
}

impl RenameNode {
    /// Renames `id` to `new_name`.
    pub fn new(id: NodeId, new_name: impl Into<String>) -> Self {
        Self {
            id,
            new_name: new_name.into(),
            old_name: None,
        }
    }
}

impl Command for RenameNode {
    fn label_key(&self) -> &'static str {
        "scene.rename_node"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let node = scene.node_mut(self.id)?;
        self.old_name = Some(std::mem::replace(&mut node.name, self.new_name.clone()));
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let old = self.old_name.clone().ok_or(SceneError::NotApplied)?;
        scene.node_mut(self.id)?.name = old;
        Ok(())
    }
}

/// Sets the local transform of a node.
#[derive(Debug, Clone)]
pub struct SetTransform {
    id: NodeId,
    new: Transform,
    old: Option<Transform>,
}

impl SetTransform {
    /// Sets the local transform of `id`.
    pub fn new(id: NodeId, transform: Transform) -> Self {
        Self {
            id,
            new: transform,
            old: None,
        }
    }

    /// Records a change that was already previewed: undo restores `previous` rather than the
    /// transform found when the command is applied (used by interactive drags).
    pub fn from_to(id: NodeId, previous: Transform, new: Transform) -> Self {
        Self {
            id,
            new,
            old: Some(previous),
        }
    }
}

impl Command for SetTransform {
    fn label_key(&self) -> &'static str {
        "scene.set_transform"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let node = scene.node_mut(self.id)?;
        let current = std::mem::replace(&mut node.transform, self.new);
        self.old.get_or_insert(current);
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let old = self.old.ok_or(SceneError::NotApplied)?;
        scene.node_mut(self.id)?.transform = old;
        Ok(())
    }
}

/// Moves a node under another parent (or to the root level).
#[derive(Debug, Clone)]
pub struct ReparentNode {
    id: NodeId,
    parent: Option<NodeId>,
    index: usize,
    previous: Option<(Option<NodeId>, usize)>,
}

impl ReparentNode {
    /// Moves `id` to the end of `parent`'s children (`None` = root level).
    pub fn new(id: NodeId, parent: Option<NodeId>) -> Self {
        Self::at(id, parent, usize::MAX)
    }

    /// Moves `id` to position `index` among `parent`'s children (clamped).
    pub fn at(id: NodeId, parent: Option<NodeId>, index: usize) -> Self {
        Self {
            id,
            parent,
            index,
            previous: None,
        }
    }
}

impl Command for ReparentNode {
    fn label_key(&self) -> &'static str {
        "scene.reparent_node"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        self.previous = Some(scene.move_node(self.id, self.parent, self.index)?);
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let (parent, index) = self.previous.ok_or(SceneError::NotApplied)?;
        scene.move_node(self.id, parent, index).map(drop)
    }
}

/// Replaces the mesh of a mesh node with an edited one (extrude, inset, bevel...).
#[derive(Debug, Clone)]
pub struct SetMesh {
    id: NodeId,
    new: SharedMesh,
    /// Mesh before the command ran: `Some(None)` means the node was still its primitive.
    old: Option<Option<SharedMesh>>,
}

impl SetMesh {
    /// Makes `mesh` the geometry of node `id`.
    pub fn new(id: NodeId, mesh: SharedMesh) -> Self {
        Self {
            id,
            new: mesh,
            old: None,
        }
    }
}

impl Command for SetMesh {
    fn label_key(&self) -> &'static str {
        "scene.edit_mesh"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let node = scene.node_mut(self.id)?;
        if !matches!(node.kind, NodeKind::Mesh(_)) {
            return Err(SceneError::NotAMesh(self.id));
        }
        self.old = Some(node.edited.replace(self.new.clone()));
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let old = self.old.take().ok_or(SceneError::NotApplied)?;
        scene.node_mut(self.id)?.edited = old;
        Ok(())
    }
}
