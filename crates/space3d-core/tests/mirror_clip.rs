//! The clip of a mirror (project format 27, ADR-0133).

use serde_json::{Value, json};
use space3d_core::{
    AddNode, ClipSide, History, MirrorParams, Modifier, ModifierKind, NodeId, NodeKind,
    PrimitiveKind, ProjectError, Scene, SetModifiers, scene_from_json, scene_to_json,
};

fn mirror(clip: ClipSide) -> Modifier {
    Modifier::new(ModifierKind::Mirror(MirrorParams {
        clip,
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

fn clip_of(scene: &Scene, id: NodeId) -> ClipSide {
    let ModifierKind::Mirror(p) = scene.node(id).unwrap().modifiers[0].kind else {
        panic!("a mirror")
    };
    p.clip
}

#[test]
fn a_clip_round_trips_and_is_absent_when_off() {
    let (mut scene, mut history, id) = cube_scene();
    for side in [ClipSide::Positive, ClipSide::Negative] {
        history
            .execute(&mut scene, SetModifiers::new(id, vec![mirror(side)]))
            .unwrap();
        assert_eq!(stored(&scene)["clip"], json!(side.id()));
        let text = scene_to_json(&scene).unwrap();
        let loaded = scene_from_json(&text).unwrap();
        assert_eq!(clip_of(&loaded, id), side);
        assert_eq!(scene_to_json(&loaded).unwrap(), text);
    }
    history
        .execute(
            &mut scene,
            SetModifiers::new(id, vec![mirror(ClipSide::Off)]),
        )
        .unwrap();
    assert!(stored(&scene).get("clip").is_none());
}

#[test]
fn a_version_26_mirror_does_not_clip() {
    let (mut scene, mut history, id) = cube_scene();
    history
        .execute(
            &mut scene,
            SetModifiers::new(id, vec![mirror(ClipSide::Off)]),
        )
        .unwrap();
    let mut doc: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    doc["version"] = json!(26);
    let loaded = scene_from_json(&doc.to_string()).unwrap();
    assert_eq!(clip_of(&loaded, id), ClipSide::Off);
}

#[test]
fn an_unknown_clip_is_refused_on_load() {
    let (mut scene, mut history, id) = cube_scene();
    history
        .execute(
            &mut scene,
            SetModifiers::new(id, vec![mirror(ClipSide::Positive)]),
        )
        .unwrap();
    let mut doc: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    doc["scene"]["nodes"][0]["modifiers"][0]["clip"] = json!("both");
    assert!(matches!(
        scene_from_json(&doc.to_string()),
        Err(ProjectError::Invalid(_))
    ));
}

#[test]
fn the_clip_changes_what_the_node_draws() {
    // The default cube is centred on the plane: clipping it gives the same solid again (cut in
    // two, mirrored back), with the same bounds, and one undo step restores the plain mirror.
    let (mut scene, mut history, id) = cube_scene();
    history
        .execute(
            &mut scene,
            SetModifiers::new(id, vec![mirror(ClipSide::Off)]),
        )
        .unwrap();
    let plain = scene.node(id).unwrap().mesh().unwrap().faces().count();
    history
        .execute(
            &mut scene,
            SetModifiers::new(id, vec![mirror(ClipSide::Positive)]),
        )
        .unwrap();
    let clipped = scene.node(id).unwrap().mesh().unwrap().faces().count();
    assert_ne!(
        plain, clipped,
        "the clipped mesh is rebuilt from the cut halves"
    );
    history.undo(&mut scene).unwrap();
    assert_eq!(
        scene.node(id).unwrap().mesh().unwrap().faces().count(),
        plain
    );
    assert_eq!(clip_of(&scene, id), ClipSide::Off);
}
