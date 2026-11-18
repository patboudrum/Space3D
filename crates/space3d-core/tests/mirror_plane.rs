//! A free mirror plane: project format 25 and "plane of another object".

use glam::{DQuat, DVec3};
use serde_json::{Value, json};
use space3d_core::{
    AddNode, Axis, History, MirrorParams, Modifier, ModifierKind, NodeId, NodeKind, PrimitiveKind,
    ProjectError, Scene, SetModifiers, SetTransform, Transform, scene_from_json, scene_to_json,
};

fn mirror_with(normal: Option<DVec3>) -> Modifier {
    Modifier::new(ModifierKind::Mirror(MirrorParams {
        normal,
        offset: 1.5,
        ..MirrorParams::default()
    }))
}

fn cube_scene() -> (Scene, History, NodeId) {
    let mut scene = Scene::new();
    let mut history = History::default();
    let id = scene.allocate_id();
    history
        .execute(
            &mut scene,
            AddNode::new(id, "Obj", NodeKind::Mesh(PrimitiveKind::Cube)),
        )
        .unwrap();
    (scene, history, id)
}

fn stored(scene: &Scene) -> Value {
    let doc: Value = serde_json::from_str(&scene_to_json(scene).unwrap()).unwrap();
    doc["scene"]["nodes"][0]["modifiers"][0].clone()
}

#[test]
fn a_free_normal_round_trips_and_is_absent_for_an_axis_plane() {
    let (mut scene, mut history, id) = cube_scene();
    let normal = DVec3::new(0.0, 0.6, 0.8);
    history
        .execute(
            &mut scene,
            SetModifiers::new(id, vec![mirror_with(Some(normal))]),
        )
        .unwrap();
    assert_eq!(stored(&scene)["normal"], json!([0.0, 0.6, 0.8]));
    let text = scene_to_json(&scene).unwrap();
    let loaded = scene_from_json(&text).unwrap();
    assert_eq!(
        loaded.node(id).unwrap().modifiers,
        scene.node(id).unwrap().modifiers
    );
    assert_eq!(scene_to_json(&loaded).unwrap(), text);

    history
        .execute(&mut scene, SetModifiers::new(id, vec![mirror_with(None)]))
        .unwrap();
    assert!(stored(&scene).get("normal").is_none());
}

#[test]
fn a_version_24_mirror_has_no_free_normal() {
    let (mut scene, mut history, id) = cube_scene();
    history
        .execute(&mut scene, SetModifiers::new(id, vec![mirror_with(None)]))
        .unwrap();
    let mut doc: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    doc["version"] = json!(24);
    let loaded = scene_from_json(&doc.to_string()).unwrap();
    let ModifierKind::Mirror(p) = loaded.node(id).unwrap().modifiers[0].kind else {
        panic!("a mirror")
    };
    assert_eq!(p.normal, None);
    assert_eq!(p.offset, 1.5);
}

#[test]
fn a_bad_free_normal_is_refused_on_write_and_on_load() {
    let (mut scene, mut history, id) = cube_scene();
    for bad in [DVec3::ZERO, DVec3::new(f64::NAN, 1.0, 0.0)] {
        assert!(
            history
                .execute(
                    &mut scene,
                    SetModifiers::new(id, vec![mirror_with(Some(bad))])
                )
                .is_err(),
            "{bad}"
        );
    }
    history
        .execute(
            &mut scene,
            SetModifiers::new(id, vec![mirror_with(Some(DVec3::Y))]),
        )
        .unwrap();
    let good: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    let mut zero = good.clone();
    zero["scene"]["nodes"][0]["modifiers"][0]["normal"] = json!([0.0, 0.0, 0.0]);
    assert!(matches!(
        scene_from_json(&zero.to_string()),
        Err(ProjectError::Invalid(_))
    ));
    let mut wrong = good;
    wrong["scene"]["nodes"][0]["modifiers"][0]["normal"] = json!([1.0, 2.0]);
    assert!(matches!(
        scene_from_json(&wrong.to_string()),
        Err(ProjectError::Malformed(_))
    ));
}

fn place(scene: &mut Scene, history: &mut History, t: Transform) -> NodeId {
    let id = scene.allocate_id();
    history
        .execute(scene, AddNode::new(id, "P", NodeKind::Group))
        .unwrap();
    history.execute(scene, SetTransform::new(id, t)).unwrap();
    id
}

#[test]
fn the_plane_of_an_object_is_found_in_the_local_space_of_the_mirrored_one() {
    let (mut scene, mut history, cube) = cube_scene();
    history
        .execute(
            &mut scene,
            SetTransform::new(
                cube,
                Transform {
                    scale: DVec3::splat(2.0),
                    ..Transform::IDENTITY
                },
            ),
        )
        .unwrap();
    let wall = place(
        &mut scene,
        &mut history,
        Transform {
            translation: DVec3::new(6.0, 0.0, 0.0),
            ..Transform::IDENTITY
        },
    );
    let (normal, distance) = scene.plane_in_local_space(cube, wall, Axis::X).unwrap();
    assert!((normal - DVec3::X).length() < 1e-12, "{normal}");
    assert!(
        (distance - 3.0).abs() < 1e-12,
        "(6 / 2) in the cube's units"
    );
}

#[test]
fn the_plane_stays_the_same_plane_under_a_turn_and_a_non_uniform_scale() {
    let (mut scene, mut history, cube) = cube_scene();
    history
        .execute(
            &mut scene,
            SetTransform::new(
                cube,
                Transform {
                    translation: DVec3::new(1.0, -2.0, 3.0),
                    rotation: DQuat::from_rotation_y(0.7),
                    scale: DVec3::new(3.0, 1.0, 0.5),
                },
            ),
        )
        .unwrap();
    let other = Transform {
        translation: DVec3::new(4.0, 5.0, -1.0),
        rotation: DQuat::from_euler(glam::EulerRot::XYZ, 0.4, -0.3, 1.1),
        scale: DVec3::new(2.0, 2.0, 2.0),
    };
    let wall = place(&mut scene, &mut history, other);
    for axis in Axis::ALL {
        let (normal, distance) = scene.plane_in_local_space(cube, wall, axis).unwrap();
        assert!((normal.length() - 1.0).abs() < 1e-12);
        // Points of the other object's plane (its origin + any two other axes).
        let (u, v) = match axis {
            Axis::X => (Axis::Y, Axis::Z),
            Axis::Y => (Axis::X, Axis::Z),
            Axis::Z => (Axis::X, Axis::Y),
        };
        let wall_world = scene.world_matrix(wall).unwrap();
        let to_local = scene.world_matrix(cube).unwrap().inverse();
        for (a, b) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (-2.0, 3.0)] {
            let world = wall_world.transform_point3(u.unit() * a + v.unit() * b);
            let local = to_local.transform_point3(world);
            assert!(
                (normal.dot(local) - distance).abs() < 1e-9,
                "{axis:?} {a} {b}: off the plane"
            );
        }
    }
}

#[test]
fn unknown_and_flat_nodes_give_no_plane() {
    let (mut scene, mut history, cube) = cube_scene();
    let other = place(&mut scene, &mut history, Transform::IDENTITY);
    let unknown = scene.allocate_id();
    assert_eq!(scene.plane_in_local_space(cube, unknown, Axis::X), None);
    assert_eq!(scene.plane_in_local_space(unknown, other, Axis::X), None);
    let flat = place(
        &mut scene,
        &mut history,
        Transform {
            scale: DVec3::new(1.0, 0.0, 1.0),
            ..Transform::IDENTITY
        },
    );
    assert_eq!(scene.plane_in_local_space(flat, other, Axis::X), None);
    assert_eq!(
        scene.plane_in_local_space(cube, flat, Axis::Y),
        None,
        "the other object's axis collapsed"
    );
}
