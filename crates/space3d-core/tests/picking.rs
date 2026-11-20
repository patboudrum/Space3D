//! Ray picking against scene meshes and the preview-then-commit transform command.

use glam::{DQuat, DVec3};
use space3d_core::{
    AddNode, History, NodeId, NodeKind, PrimitiveKind, Ray, Scene, SetTransform, Transform, pick,
    scene_from_json, scene_to_json,
};

fn add(scene: &mut Scene, kind: NodeKind, transform: Transform, parent: Option<NodeId>) -> NodeId {
    let id = scene.allocate_id();
    History::default()
        .execute(
            scene,
            AddNode::new(id, "n", kind)
                .under(parent)
                .with_transform(transform),
        )
        .unwrap();
    id
}

fn at(x: f64, y: f64, z: f64) -> Transform {
    Transform::from_translation(DVec3::new(x, y, z))
}

fn cube() -> NodeKind {
    NodeKind::Mesh(PrimitiveKind::Cube)
}

fn down_ray(x: f64, z: f64) -> Ray {
    Ray {
        origin: DVec3::new(x, 10.0, z),
        dir: DVec3::NEG_Y,
    }
}

#[test]
fn picks_the_nearest_mesh_and_the_top_face() {
    let mut scene = Scene::new();
    let low = add(&mut scene, cube(), at(0.0, 1.0, 0.0), None);
    let high = add(&mut scene, cube(), at(0.0, 5.0, 0.0), None);
    let hit = pick(&scene, down_ray(0.0, 0.0)).expect("hit");
    assert_eq!(hit.node, high);
    assert!((hit.t - 4.0).abs() < 1e-9, "top of the high cube at y = 6");
    assert_ne!(hit.node, low);
    let mesh = PrimitiveKind::Cube.mesh();
    assert!(mesh.face_normal(hit.face.unwrap()).dot(DVec3::Y) > 0.99);
    assert!(pick(&scene, down_ray(7.0, 0.0)).is_none());
}

#[test]
fn groups_are_not_pickable_but_their_children_follow_the_parent() {
    let mut scene = Scene::new();
    let group = add(&mut scene, NodeKind::Group, at(20.0, 0.0, 0.0), None);
    let child = add(&mut scene, cube(), Transform::IDENTITY, Some(group));
    assert!(pick(&scene, down_ray(0.0, 0.0)).is_none());
    assert_eq!(pick(&scene, down_ray(20.0, 0.5)).unwrap().node, child);
}

#[test]
fn rotation_and_scale_are_honoured() {
    let mut scene = Scene::new();
    let flat = Transform {
        scale: DVec3::new(1.0, 0.1, 1.0),
        rotation: DQuat::from_rotation_y(0.7),
        ..Transform::IDENTITY
    };
    let id = add(&mut scene, cube(), flat, None);
    let hit = pick(&scene, down_ray(0.0, 0.0)).unwrap();
    assert_eq!(hit.node, id);
    assert!((hit.t - 9.9).abs() < 1e-9, "top at y = 0.1, got {}", hit.t);
}

#[test]
fn degenerate_scale_is_skipped_not_a_crash() {
    let mut scene = Scene::new();
    add(
        &mut scene,
        cube(),
        Transform {
            scale: DVec3::ZERO,
            ..Transform::IDENTITY
        },
        None,
    );
    assert!(pick(&scene, down_ray(0.0, 0.0)).is_none());
}

#[test]
fn previewed_transform_commits_as_a_single_undo_step() {
    let mut scene = Scene::new();
    let mut history = History::default();
    let id = add(&mut scene, cube(), at(1.0, 0.0, 0.0), None);
    let original = scene.node(id).unwrap().transform;
    let moved = at(4.0, 0.0, 0.0);
    // The UI previews without touching the scene, then commits once with the pre-drag value.
    history
        .execute(&mut scene, SetTransform::from_to(id, original, moved))
        .unwrap();
    assert_eq!(scene.node(id).unwrap().transform, moved);
    history.undo(&mut scene).unwrap();
    assert_eq!(scene.node(id).unwrap().transform, original);
    history.redo(&mut scene).unwrap();
    assert_eq!(scene.node(id).unwrap().transform, moved);
    history.undo(&mut scene).unwrap();
    assert_eq!(scene.node(id).unwrap().transform, original);
}

#[test]
fn every_primitive_survives_a_project_round_trip() {
    let mut scene = Scene::new();
    for kind in PrimitiveKind::ALL {
        add(&mut scene, NodeKind::Mesh(kind), Transform::IDENTITY, None);
    }
    let json = scene_to_json(&scene).unwrap();
    assert_eq!(scene_from_json(&json).unwrap(), scene);
    // `cube` is the identifier older projects already used.
    assert!(json.contains("\"kind\": \"cube\""));
}
