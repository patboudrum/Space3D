//! A mirror plane that follows another object (project format 26, ADR-0132).

use glam::{DQuat, DVec3};
use serde_json::{Value, json};
use space3d_core::{
    AddNode, Axis, History, MirrorParams, Modifier, ModifierKind, NodeId, NodeKind, PlaneLink,
    PrimitiveKind, ProjectError, RemoveNode, ReparentNode, Scene, SetModifiers, SetTransform,
    Transform, scene_from_json, scene_to_json,
};

fn at(x: f64) -> Transform {
    Transform {
        translation: DVec3::new(x, 0.0, 0.0),
        ..Transform::IDENTITY
    }
}

fn linked(object: NodeId, axis: Axis) -> Modifier {
    Modifier::new(ModifierKind::Mirror(MirrorParams {
        link: Some(PlaneLink {
            object: object.raw(),
            axis,
        }),
        ..MirrorParams::default()
    }))
}

fn mirror_of(scene: &Scene, id: NodeId) -> MirrorParams {
    let ModifierKind::Mirror(p) = scene.node(id).unwrap().modifiers[0].kind else {
        panic!("a mirror")
    };
    p
}

/// The furthest point of the drawn mesh along X.
fn reach(scene: &Scene, id: NodeId) -> f64 {
    scene
        .node(id)
        .unwrap()
        .mesh()
        .unwrap()
        .positions()
        .iter()
        .map(|p| p.x)
        .fold(f64::MIN, f64::max)
}

struct World {
    scene: Scene,
    history: History,
    cube: NodeId,
    wall: NodeId,
}

fn world() -> World {
    let mut scene = Scene::new();
    let mut history = History::default();
    let cube = scene.allocate_id();
    let wall = scene.allocate_id();
    history
        .execute(
            &mut scene,
            AddNode::new(cube, "Cube", NodeKind::Mesh(PrimitiveKind::Cube)),
        )
        .unwrap();
    history
        .execute(&mut scene, AddNode::new(wall, "Wall", NodeKind::Group))
        .unwrap();
    history
        .execute(&mut scene, SetTransform::new(wall, at(5.0)))
        .unwrap();
    history
        .execute(
            &mut scene,
            SetModifiers::new(cube, vec![linked(wall, Axis::X)]),
        )
        .unwrap();
    World {
        scene,
        history,
        cube,
        wall,
    }
}

#[test]
fn the_plane_goes_to_the_object_when_the_link_is_made() {
    let w = world();
    let p = mirror_of(&w.scene, w.cube);
    assert_eq!(p.normal, Some(DVec3::X));
    assert!((p.offset - 5.0).abs() < 1e-12, "{}", p.offset);
    let top = reach(&w.scene, w.cube);
    assert!(
        (top - 11.0).abs() < 1e-9,
        "mirrored about x = 5 (cube spans -1..1): {top}"
    );
}

#[test]
fn moving_the_object_moves_the_plane_in_one_undo_step_with_it() {
    let mut w = world();
    let steps = w.history.undo_len();
    w.history
        .execute(&mut w.scene, SetTransform::new(w.wall, at(8.0)))
        .unwrap();
    assert_eq!(w.history.undo_len(), steps + 1, "no step of its own");
    assert!((mirror_of(&w.scene, w.cube).offset - 8.0).abs() < 1e-12);
    assert!((reach(&w.scene, w.cube) - 17.0).abs() < 1e-9);

    w.history.undo(&mut w.scene).unwrap();
    assert!((mirror_of(&w.scene, w.cube).offset - 5.0).abs() < 1e-12);
    assert!((reach(&w.scene, w.cube) - 11.0).abs() < 1e-9);
    w.history.redo(&mut w.scene).unwrap();
    assert!((reach(&w.scene, w.cube) - 17.0).abs() < 1e-9);
}

#[test]
fn turning_the_object_turns_the_plane() {
    let mut w = world();
    let turn = Transform {
        rotation: DQuat::from_rotation_z(std::f64::consts::FRAC_PI_2),
        ..at(5.0)
    };
    w.history
        .execute(&mut w.scene, SetTransform::new(w.wall, turn))
        .unwrap();
    let p = mirror_of(&w.scene, w.cube);
    let normal = p.normal.unwrap();
    assert!((normal - DVec3::Y).length() < 1e-12, "{normal}");
    assert!(p.offset.abs() < 1e-12, "the wall's origin is at y = 0");
}

#[test]
fn the_plane_follows_a_parent_of_the_object_too() {
    let mut w = world();
    let group = w.scene.allocate_id();
    w.history
        .execute(&mut w.scene, AddNode::new(group, "Rig", NodeKind::Group))
        .unwrap();
    w.history
        .execute(&mut w.scene, SetTransform::new(w.wall, at(1.0)))
        .unwrap();
    w.history
        .execute(&mut w.scene, ReparentNode::new(w.wall, Some(group)))
        .unwrap();
    assert!((mirror_of(&w.scene, w.cube).offset - 1.0).abs() < 1e-12);
    w.history
        .execute(&mut w.scene, SetTransform::new(group, at(4.0)))
        .unwrap();
    assert!((mirror_of(&w.scene, w.cube).offset - 5.0).abs() < 1e-12);
}

#[test]
fn an_unrelated_edit_leaves_the_drawn_mesh_alone() {
    let mut w = world();
    let before = w.scene.node(w.cube).unwrap().shared_mesh().unwrap().id();
    let other = w.scene.allocate_id();
    w.history
        .execute(&mut w.scene, AddNode::new(other, "Other", NodeKind::Group))
        .unwrap();
    w.history
        .execute(&mut w.scene, SetTransform::new(other, at(3.0)))
        .unwrap();
    let after = w.scene.node(w.cube).unwrap().shared_mesh().unwrap().id();
    assert_eq!(before, after, "no re-evaluation, no new GPU upload");
}

#[test]
fn a_deleted_object_leaves_the_last_plane_and_undoing_restores_the_link() {
    let mut w = world();
    w.history
        .execute(&mut w.scene, SetTransform::new(w.wall, at(7.0)))
        .unwrap();
    w.history
        .execute(&mut w.scene, RemoveNode::new(w.wall))
        .unwrap();
    let p = mirror_of(&w.scene, w.cube);
    assert!((p.offset - 7.0).abs() < 1e-12, "the last known plane stays");
    assert!(p.link.is_some(), "the link is kept, dangling");
    assert!((reach(&w.scene, w.cube) - 15.0).abs() < 1e-9);

    w.history.undo(&mut w.scene).unwrap();
    w.history
        .execute(&mut w.scene, SetTransform::new(w.wall, at(2.0)))
        .unwrap();
    assert!((mirror_of(&w.scene, w.cube).offset - 2.0).abs() < 1e-12);
}

#[test]
fn an_object_cannot_follow_itself() {
    let mut w = world();
    w.history
        .execute(
            &mut w.scene,
            SetModifiers::new(w.cube, vec![linked(w.cube, Axis::X)]),
        )
        .unwrap();
    w.history
        .execute(&mut w.scene, SetTransform::new(w.cube, at(3.0)))
        .unwrap();
    let p = mirror_of(&w.scene, w.cube);
    assert_eq!((p.normal, p.offset), (None, 0.0), "the stored plane");
}

#[test]
fn a_linked_mirror_round_trips_and_an_older_file_has_no_link() {
    let w = world();
    let text = scene_to_json(&w.scene).unwrap();
    let doc: Value = serde_json::from_str(&text).unwrap();
    let nodes = &doc["scene"]["nodes"];
    let mirror = nodes
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == json!(w.cube.raw()))
        .unwrap()["modifiers"][0]
        .clone();
    assert_eq!(mirror["link"], json!({"object": w.wall.raw(), "axis": "x"}));
    let loaded = scene_from_json(&text).unwrap();
    assert_eq!(
        loaded.node(w.cube).unwrap().modifiers,
        w.scene.node(w.cube).unwrap().modifiers
    );
    assert_eq!(scene_to_json(&loaded).unwrap(), text);

    let mut old = doc;
    old["version"] = json!(25);
    for n in old["scene"]["nodes"].as_array_mut().unwrap() {
        if let Some(m) = n.get_mut("modifiers").and_then(|m| m.get_mut(0)) {
            m.as_object_mut().unwrap().remove("link");
        }
    }
    let loaded = scene_from_json(&old.to_string()).unwrap();
    assert_eq!(mirror_of(&loaded, w.cube).link, None);
}

#[test]
fn loading_follows_the_object_where_the_file_has_it() {
    let w = world();
    let mut doc: Value = serde_json::from_str(&scene_to_json(&w.scene).unwrap()).unwrap();
    for n in doc["scene"]["nodes"].as_array_mut().unwrap() {
        if n["id"] == json!(w.wall.raw()) {
            n["translation"] = json!([9.0, 0.0, 0.0]);
        }
    }
    let loaded = scene_from_json(&doc.to_string()).unwrap();
    assert!((mirror_of(&loaded, w.cube).offset - 9.0).abs() < 1e-12);
    assert!((reach(&loaded, w.cube) - 19.0).abs() < 1e-9);
}

#[test]
fn a_link_to_a_missing_object_loads_and_a_bad_axis_is_refused() {
    let w = world();
    let mut doc: Value = serde_json::from_str(&scene_to_json(&w.scene).unwrap()).unwrap();
    let find = |doc: &mut Value| {
        doc["scene"]["nodes"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|n| n["id"] == json!(w.cube.raw()))
            .unwrap()["modifiers"][0]
            .take()
    };
    let mirror = find(&mut doc);
    let set = |doc: &mut Value, mirror: Value| {
        for n in doc["scene"]["nodes"].as_array_mut().unwrap() {
            if n["id"] == json!(w.cube.raw()) {
                n["modifiers"][0] = mirror.clone();
            }
        }
    };
    let mut dangling = mirror.clone();
    dangling["link"]["object"] = json!(9999);
    set(&mut doc, dangling);
    let loaded = scene_from_json(&doc.to_string()).unwrap();
    assert!((mirror_of(&loaded, w.cube).offset - 5.0).abs() < 1e-12);

    let mut bad = mirror;
    bad["link"]["axis"] = json!("w");
    set(&mut doc, bad);
    assert!(matches!(
        scene_from_json(&doc.to_string()),
        Err(ProjectError::Invalid(_))
    ));
}

#[test]
fn resolving_with_other_matrices_leaves_the_scene_and_the_stack_alone() {
    let w = world();
    let stored = w.scene.node(w.cube).unwrap().modifiers.clone();
    let moved = glam::DMat4::from_translation(DVec3::new(9.0, 0.0, 0.0));
    let live = w.scene.resolved_modifiers_with(w.cube, &stored, &|id| {
        if id == w.wall {
            Some(moved)
        } else {
            w.scene.world_matrix(id)
        }
    });
    let ModifierKind::Mirror(p) = live[0].kind else {
        panic!("a mirror")
    };
    assert_eq!(p.offset, 9.0, "the plane is where the wall would be");
    assert_eq!(p.normal, Some(DVec3::X));
    assert_eq!(w.scene.node(w.cube).unwrap().modifiers, stored);
    assert_eq!(mirror_of(&w.scene, w.cube).offset, 5.0);
    // The same matrices as the scene's give the scene's own answer.
    assert_eq!(
        w.scene
            .resolved_modifiers_with(w.cube, &stored, &|id| w.scene.world_matrix(id)),
        w.scene.resolved_modifiers(w.cube, &stored)
    );
}

#[test]
fn a_link_that_cannot_be_resolved_keeps_the_stored_plane_with_other_matrices() {
    let w = world();
    let stored = w.scene.node(w.cube).unwrap().modifiers.clone();
    let live = w.scene.resolved_modifiers_with(w.cube, &stored, &|_| None);
    assert_eq!(live, stored);
    let ModifierKind::Mirror(p) = live[0].kind else {
        panic!("a mirror")
    };
    assert_eq!(p.offset, 5.0);
}

#[test]
fn the_plane_between_two_matrices_is_the_plane_in_local_space() {
    let w = world();
    let direct = w.scene.plane_in_local_space(w.cube, w.wall, Axis::X);
    let between = Scene::plane_between(
        w.scene.world_matrix(w.cube).unwrap(),
        w.scene.world_matrix(w.wall).unwrap(),
        Axis::X,
    );
    assert_eq!(direct, between);
    assert_eq!(between, Some((DVec3::X, 5.0)));
    assert_eq!(
        Scene::plane_between(glam::DMat4::ZERO, glam::DMat4::IDENTITY, Axis::X),
        None,
        "a collapsed transform gives no plane"
    );
}
