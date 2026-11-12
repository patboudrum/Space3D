//! Adding imported models (glTF, OBJ) to the scene as one undo step.
//!
//! The file readers of `space3d-io` produce a tree of [`ImportedNode`]s; [`ImportNodes`] gives
//! them ids and puts them at the top level of the scene. Imported meshes are ordinary edited
//! meshes (`Node::edited`), so they save, render and edit like any other object.

use space3d_mesh::HalfEdgeMesh;

use crate::command::Command;
use crate::primitive::PrimitiveKind;
use crate::scene::{Node, NodeId, NodeKind, Scene, SceneError, Transform};
use crate::shared_mesh::SharedMesh;

/// Most nodes one import may add (a corrupt or hostile file cannot flood the scene).
pub const MAX_IMPORTED_NODES: usize = 100_000;

/// A node read from a model file, before it has an id.
#[derive(Debug, Clone)]
pub struct ImportedNode {
    /// Display name.
    pub name: String,
    /// Local transform relative to the parent.
    pub transform: Transform,
    /// Geometry; `None` for a pure container.
    pub mesh: Option<HalfEdgeMesh>,
    /// Children, in order.
    pub children: Vec<ImportedNode>,
}

impl ImportedNode {
    /// Number of nodes in this subtree, itself included.
    pub fn count(&self) -> usize {
        1 + self.children.iter().map(ImportedNode::count).sum::<usize>()
    }
}

/// Adds imported trees as new top-level nodes.
///
/// Refused, leaving the scene untouched, if the trees hold more than [`MAX_IMPORTED_NODES`] nodes.
#[derive(Debug, Clone)]
pub struct ImportNodes {
    /// One entry per tree, each in parent-first order with links already set.
    trees: Vec<Vec<Node>>,
    /// Trees inserted by `apply`, to remove on a failed apply and on undo.
    inserted: Vec<NodeId>,
}

impl ImportNodes {
    /// Reserves ids in `scene` for every node of `roots`. The scene gains nothing until the
    /// command is executed.
    pub fn new(scene: &mut Scene, roots: Vec<ImportedNode>) -> Result<Self, SceneError> {
        let total: usize = roots.iter().map(ImportedNode::count).sum();
        if total > MAX_IMPORTED_NODES {
            return Err(SceneError::MeshEdit(format!(
                "the model has {total} nodes (the limit is {MAX_IMPORTED_NODES})"
            )));
        }
        let trees = roots
            .into_iter()
            .map(|root| {
                let mut nodes = Vec::with_capacity(root.count());
                flatten(scene, root, None, &mut nodes);
                nodes
            })
            .collect();
        Ok(Self {
            trees,
            inserted: Vec::new(),
        })
    }

    /// Id of the first imported top-level node (to select it afterwards).
    pub fn first_root(&self) -> Option<NodeId> {
        self.trees.first().and_then(|t| t.first()).map(|n| n.id)
    }

    /// Ids of every imported top-level node.
    pub fn roots(&self) -> Vec<NodeId> {
        self.trees
            .iter()
            .filter_map(|t| t.first())
            .map(|n| n.id)
            .collect()
    }
}

/// Appends `node` and its descendants to `out` (parent first), with ids and links set.
fn flatten(scene: &mut Scene, node: ImportedNode, parent: Option<NodeId>, out: &mut Vec<Node>) {
    let id = scene.allocate_id();
    let mut built = Node::new(id, node.name, NodeKind::Mesh(PrimitiveKind::Cube));
    built.transform = node.transform;
    built.parent = parent;
    match node.mesh {
        Some(mesh) => built.edited = Some(SharedMesh::new(mesh)),
        None => built.kind = NodeKind::Group,
    }
    let slot = out.len();
    out.push(built);
    let mut children = Vec::with_capacity(node.children.len());
    for child in node.children {
        children.push(out.len());
        flatten(scene, child, Some(id), out);
    }
    out[slot].children = children.into_iter().map(|i| out[i].id).collect();
}

impl Command for ImportNodes {
    fn label_key(&self) -> &'static str {
        "scene.import"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        self.inserted.clear();
        for tree in &self.trees {
            let result = scene.insert_subtree(None, usize::MAX, tree.clone());
            match (result, tree.first()) {
                (Ok(()), Some(top)) => self.inserted.push(top.id),
                (Ok(()), None) => {}
                (Err(err), _) => {
                    self.undo(scene)?;
                    return Err(err);
                }
            }
        }
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        for id in self.inserted.drain(..).rev() {
            scene.remove_subtree(id)?;
        }
        Ok(())
    }
}
