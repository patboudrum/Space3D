//! What the 3D viewport has to draw: the mesh nodes of the scene with their world matrices,
//! including a live (not yet committed) gizmo preview.

use glam::DMat4;
use space3d_core::{NodeId, Scene, SharedMesh, Transform, evaluate_modifiers};

/// A transform being dragged: shown immediately, committed to the history on release.
pub(crate) type Preview = Option<(NodeId, Transform)>;

/// A mesh shown instead of a node's real one while a face is dragged.
pub(crate) type MeshPreview = Option<(NodeId, SharedMesh)>;

/// One mesh node ready to be drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneObject {
    /// The scene node.
    pub node: NodeId,
    /// Its mesh (the id identifies the geometry: it changes when the mesh is edited).
    pub mesh: SharedMesh,
    /// Local-to-world matrix.
    pub world: DMat4,
    /// Whether the node is selected.
    pub selected: bool,
    /// Face of `mesh` to highlight (only set on the selected node): the one showing the selected
    /// base face.
    pub face: Option<u32>,
}

/// World matrix of `id`, using the previewed transform for the node being dragged.
pub(crate) fn world_with_preview(scene: &Scene, id: NodeId, preview: Preview) -> Option<DMat4> {
    let node = scene.node(id)?;
    let local = match preview {
        Some((previewed, transform)) if previewed == id => transform,
        _ => node.transform,
    };
    let local = local.matrix();
    match node.parent {
        Some(parent) => Some(world_with_preview(scene, parent, preview)? * local),
        None => Some(local),
    }
}

/// Every mesh node of the scene, in hierarchy order.
pub(crate) fn collect(
    scene: &Scene,
    selection: Option<NodeId>,
    face: Option<u32>,
    preview: Preview,
    mesh_preview: &MeshPreview,
) -> Vec<SceneObject> {
    scene
        .walk()
        .into_iter()
        .filter_map(|(id, _)| {
            let node = scene.node(id)?;
            let selected = selection == Some(id);
            // The base face the editor selected, as the face of the drawn mesh that shows it.
            let (mesh, face) = match mesh_preview {
                Some((previewed, base)) if *previewed == id => {
                    // A dragged face: the stack is re-run on the moved base mesh.
                    match evaluate_modifiers(base, &node.modifiers) {
                        Some(evaluated) => {
                            let face = face.and_then(|f| evaluated.display_face(f));
                            (evaluated.mesh, face)
                        }
                        None => (base.clone(), face),
                    }
                }
                _ => (
                    node.shared_mesh()?.clone(),
                    face.and_then(|f| node.display_face(f)),
                ),
            };
            Some(SceneObject {
                node: id,
                mesh,
                world: world_with_preview(scene, id, preview)?,
                selected,
                face: face.filter(|_| selected),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;
    use space3d_core::{AddNode, History, NodeKind, PrimitiveKind};

    fn add(scene: &mut Scene, kind: NodeKind, x: f64, parent: Option<NodeId>) -> NodeId {
        let id = scene.allocate_id();
        History::default()
            .execute(
                scene,
                AddNode::new(id, "n", kind)
                    .under(parent)
                    .with_transform(Transform::from_translation(DVec3::new(x, 0.0, 0.0))),
            )
            .unwrap();
        id
    }

    #[test]
    fn only_mesh_nodes_are_listed_and_the_preview_moves_descendants() {
        let cube = NodeKind::Mesh(PrimitiveKind::Cube);
        let mut scene = Scene::new();
        let group = add(&mut scene, NodeKind::Group, 10.0, None);
        let child = add(&mut scene, cube, 1.0, Some(group));
        let objects = collect(&scene, Some(child), Some(3), None, &None);
        assert_eq!(objects.len(), 1);
        assert_eq!(objects[0].node, child);
        assert!(objects[0].selected && objects[0].face == Some(3));
        assert_eq!(objects[0].world.w_axis.x, 11.0);

        let moved = Transform::from_translation(DVec3::new(20.0, 0.0, 0.0));
        let objects = collect(&scene, None, Some(3), Some((group, moved)), &None);
        assert_eq!(
            objects[0].world.w_axis.x, 21.0,
            "child follows the previewed parent"
        );
        assert_eq!(
            objects[0].face, None,
            "face highlight only on the selected node"
        );
        assert_eq!(
            scene.node(group).unwrap().transform.translation.x,
            10.0,
            "scene untouched"
        );
    }
}
