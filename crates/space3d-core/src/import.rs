//! Adding imported models (glTF, OBJ) to the scene as one undo step.
//!
//! The file readers of `space3d-io` produce a tree of [`ImportedNode`]s; [`ImportNodes`] gives
//! them ids and puts them at the top level of the scene. Imported meshes are ordinary edited
//! meshes (`Node::edited`), so they save, render and edit like any other object.

use std::collections::HashMap;
use std::sync::Arc;

use glam::DVec3;
use space3d_mesh::HalfEdgeMesh;
use space3d_spacekit::{LensParams, LightParams};

use crate::command::Command;
use crate::image_library::{ImageId, MAX_IMAGES, SceneImage};
use crate::material::{MAX_MATERIALS, Material, MaterialId, invalid};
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
    /// Geometry; `None` for a pure container. Nodes holding the same `Arc` become **instances**
    /// of one shared mesh (same identity: one GPU buffer, written once on export); editing one
    /// of them gives it a mesh of its own and leaves the others untouched.
    pub mesh: Option<Arc<HalfEdgeMesh>>,
    /// Material of the whole object: a position in the list given to [`ImportNodes::new`]
    /// (a position out of range means no material).
    pub material: Option<usize>,
    /// Per-face overrides of `material` as `(face, position)`, faces of `mesh`.
    pub face_materials: Vec<(u32, usize)>,
    /// Set when the node is a light (a node without `mesh`: a node with both is split in two by
    /// the readers). The light shines along the node's local `-Z`.
    pub light: Option<LightParams>,
    /// Children, in order.
    pub children: Vec<ImportedNode>,
}

/// A camera read from a model file, in the scene's world space (units and axes already
/// converted). The scene has no camera node: it only gives the view a point of view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImportedCamera {
    /// Where the camera stands.
    pub eye: DVec3,
    /// Unit vector the camera looks along.
    pub forward: DVec3,
    /// Vertical field of view in radians, if the file gives one.
    pub yfov: Option<f64>,
}

impl ImportedNode {
    /// Number of nodes in this subtree, itself included.
    pub fn count(&self) -> usize {
        1 + self.children.iter().map(ImportedNode::count).sum::<usize>()
    }
}

/// Adds imported trees (and the materials they use) as new top-level nodes.
///
/// Refused, leaving the scene untouched, if the trees hold more than [`MAX_IMPORTED_NODES`] nodes,
/// if a material is not valid, or if the library would hold more than [`MAX_MATERIALS`].
#[derive(Debug, Clone)]
pub struct ImportNodes {
    /// One entry per tree, each in parent-first order with links already set.
    trees: Vec<Vec<Node>>,
    /// The imported materials, under the ids their nodes already carry.
    materials: Vec<(MaterialId, Material)>,
    /// The imported pictures (see [`ImportNodes::with_images`]), added before the materials.
    images: Vec<(ImageId, SceneImage)>,
    /// Pictures that did not fit in the library, left out.
    dropped_images: usize,
    /// Vertical field of view (radians) to turn into the scene's lens focal length.
    yfov: Option<f64>,
    /// The lens replaced by `apply`, to put back on undo.
    previous_lens: Option<LensParams>,
    /// Trees inserted by `apply`, to remove on a failed apply and on undo.
    inserted: Vec<NodeId>,
}

impl ImportNodes {
    /// Reserves ids in `scene` for every node of `roots` and every material of `materials`. The
    /// scene gains nothing until the command is executed.
    pub fn new(
        scene: &mut Scene,
        roots: Vec<ImportedNode>,
        materials: Vec<Material>,
    ) -> Result<Self, SceneError> {
        let total: usize = roots.iter().map(ImportedNode::count).sum();
        if total > MAX_IMPORTED_NODES {
            return Err(SceneError::TooManyNodes {
                count: total,
                limit: MAX_IMPORTED_NODES,
            });
        }
        if scene.material_count() + materials.len() > MAX_MATERIALS {
            return Err(invalid(format!("at most {MAX_MATERIALS} materials")));
        }
        if let Some(bad) = materials.iter().find_map(|m| m.validate().err()) {
            return Err(invalid(bad));
        }
        let materials: Vec<(MaterialId, Material)> = materials
            .into_iter()
            .map(|m| (scene.allocate_material_id(), m))
            .collect();
        let ids: Vec<MaterialId> = materials.iter().map(|&(id, _)| id).collect();
        // One identity per mesh, also across the trees of one import.
        let mut shared = HashMap::new();
        let trees = roots
            .into_iter()
            .map(|root| {
                let mut nodes = Vec::with_capacity(root.count());
                flatten(scene, root, None, &ids, &mut shared, &mut nodes);
                nodes
            })
            .collect();
        Ok(Self {
            trees,
            materials,
            images: Vec::new(),
            dropped_images: 0,
            yfov: None,
            previous_lens: None,
            inserted: Vec::new(),
        })
    }

    /// Also adds `images` to the library and makes them the base maps of the imported materials:
    /// `base_maps[i]` is the position in `images` of the picture of material `i` (a position out
    /// of range, or a missing entry, means none). Pictures past the room left in the library
    /// ([`MAX_IMAGES`]) are left out, and the materials that wanted them keep a plain colour;
    /// [`ImportNodes::dropped_images`] counts them. Call it once, right after [`ImportNodes::new`].
    pub fn with_images(
        mut self,
        scene: &mut Scene,
        images: Vec<SceneImage>,
        base_maps: &[Option<usize>],
    ) -> Self {
        let room = MAX_IMAGES.saturating_sub(scene.image_count());
        self.dropped_images = images.len().saturating_sub(room);
        let ids: Vec<ImageId> = images
            .iter()
            .take(room)
            .map(|_| scene.allocate_image_id())
            .collect();
        for (i, (_, material)) in self.materials.iter_mut().enumerate() {
            material.base_map = base_maps
                .get(i)
                .copied()
                .flatten()
                .and_then(|p| ids.get(p))
                .copied();
        }
        self.images = ids.into_iter().zip(images).collect();
        self
    }

    /// How many pictures [`ImportNodes::with_images`] left out for lack of room.
    pub fn dropped_images(&self) -> usize {
        self.dropped_images
    }

    /// Also sets the lens focal length to match a camera's vertical field of view `yfov`
    /// (radians) — in the same undo step. An angle that is not valid leaves the lens alone, and a
    /// focal length outside the lens range is brought to its nearest end.
    pub fn with_yfov(mut self, yfov: f64) -> Self {
        self.yfov = Some(yfov);
        self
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

/// Appends `node` and its descendants to `out` (parent first), with ids and links set. `ids` are
/// the new material ids, by position.
fn flatten(
    scene: &mut Scene,
    node: ImportedNode,
    parent: Option<NodeId>,
    ids: &[MaterialId],
    shared: &mut HashMap<*const HalfEdgeMesh, SharedMesh>,
    out: &mut Vec<Node>,
) {
    let id = scene.allocate_id();
    let mut built = Node::new(id, node.name, NodeKind::Mesh(PrimitiveKind::Cube));
    built.transform = node.transform;
    built.parent = parent;
    match node.mesh {
        Some(mesh) => {
            let faces = mesh.face_count();
            // The map keeps each `Arc` alive, so its address cannot be reused by another mesh.
            let key = Arc::as_ptr(&mesh);
            built.edited = Some(
                shared
                    .entry(key)
                    .or_insert_with(|| SharedMesh::from_arc(mesh))
                    .clone(),
            );
            built.material = node.material.and_then(|i| ids.get(i)).copied();
            built.face_materials = node
                .face_materials
                .into_iter()
                .filter(|&(face, _)| (face as usize) < faces)
                .filter_map(|(face, i)| Some((face, *ids.get(i)?)))
                .collect();
        }
        None => {
            built.kind = NodeKind::Group;
            // A light that is out of range would make the whole import fail: it stays a group.
            built.light = node.light.filter(|light| light.validate().is_ok());
        }
    }
    let slot = out.len();
    out.push(built);
    let mut children = Vec::with_capacity(node.children.len());
    for child in node.children {
        children.push(out.len());
        flatten(scene, child, Some(id), ids, shared, out);
    }
    out[slot].children = children.into_iter().map(|i| out[i].id).collect();
}

impl Command for ImportNodes {
    fn label_key(&self) -> &'static str {
        "scene.import"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        self.inserted.clear();
        self.previous_lens = None;
        if scene.materials.len() + self.materials.len() > MAX_MATERIALS {
            return Err(invalid(format!("at most {MAX_MATERIALS} materials")));
        }
        if scene.images.len() + self.images.len() > MAX_IMAGES {
            return Err(invalid(format!("at most {MAX_IMAGES} images")));
        }
        for (id, image) in &self.images {
            scene.images.insert(*id, image.clone());
            scene.raise_next_image(id.raw() + 1);
        }
        for (id, material) in &self.materials {
            scene.materials.insert(*id, material.clone());
            scene.raise_next_material(id.raw() + 1);
        }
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
        if let Some(focal) = self.yfov.and_then(LensParams::focal_for_fov_y) {
            let lens = LensParams {
                focal_mm: focal,
                ..scene.lens
            };
            self.previous_lens = Some(std::mem::replace(&mut scene.lens, lens));
        }
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        if let Some(lens) = self.previous_lens.take() {
            scene.lens = lens;
        }
        for id in self.inserted.drain(..).rev() {
            scene.remove_subtree(id)?;
        }
        for (id, _) in &self.materials {
            scene.materials.remove(id);
        }
        for (id, _) in &self.images {
            scene.images.remove(id);
        }
        Ok(())
    }
}
