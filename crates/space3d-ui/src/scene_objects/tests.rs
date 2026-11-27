//! Tests of `scene_objects`.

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
    let objects = collect(&scene, Some(child), (&[3], &[]), None, (&None, &None));
    assert_eq!(objects.len(), 1);
    assert_eq!(objects[0].node, child);
    assert!(objects[0].selected && *objects[0].faces == [3]);
    assert_eq!(objects[0].world.w_axis.x, 11.0);

    let moved = Transform::from_translation(DVec3::new(20.0, 0.0, 0.0));
    let objects = collect(
        &scene,
        None,
        (&[3], &[]),
        Some((group, moved)),
        (&None, &None),
    );
    assert_eq!(
        objects[0].world.w_axis.x, 21.0,
        "child follows the previewed parent"
    );
    assert_eq!(
        *objects[0].faces,
        [] as [u32; 0],
        "face highlight only on the selected node"
    );
    assert_eq!(
        scene.node(group).unwrap().transform.translation.x,
        10.0,
        "scene untouched"
    );
}
