//! The world of a scene (P4.1): edited by one undoable command, saved in format v7, and absent
//! from older files (which then get the default sky).

use space3d_core::{
    AddNode, History, NodeKind, PROJECT_VERSION, PrimitiveKind, Scene, SceneError, SetWorld,
    WorldParams, lighting, scene_from_json, scene_to_json,
};

fn custom() -> WorldParams {
    WorldParams {
        seed: 4_000_000_000_123,
        star_density: 0.8,
        star_brightness: 2.5,
        nebula_amount: 0.9,
        nebula_scale: 3.25,
        nebula_glow: 1.5,
        palette: [[0.9, 0.1, 0.2], [0.1, 0.8, 0.3], [0.2, 0.3, 0.95]],
        light_intensity: 1.4,
    }
}

#[test]
fn a_new_scene_has_the_default_world() {
    assert_eq!(*Scene::new().world(), WorldParams::default());
}

#[test]
fn set_world_is_one_undo_step_and_redoes() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    history
        .execute(&mut scene, SetWorld::new(custom()))
        .unwrap();
    assert_eq!(*scene.world(), custom());
    let reroll = custom().reroll();
    history.execute(&mut scene, SetWorld::new(reroll)).unwrap();
    assert_eq!(*scene.world(), reroll);
    history.undo(&mut scene).unwrap();
    assert_eq!(*scene.world(), custom());
    history.undo(&mut scene).unwrap();
    assert_eq!(*scene.world(), WorldParams::default());
    history.redo(&mut scene).unwrap();
    history.redo(&mut scene).unwrap();
    assert_eq!(*scene.world(), reroll);
}

#[test]
fn an_invalid_world_is_refused_and_changes_nothing() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let bad = WorldParams {
        nebula_glow: 9.0,
        ..WorldParams::default()
    };
    let err = history.execute(&mut scene, SetWorld::new(bad)).unwrap_err();
    assert!(
        matches!(&err, SceneError::InvalidWorld(m) if m.contains("nebula_glow")),
        "{err}"
    );
    assert_eq!(*scene.world(), WorldParams::default());
    assert_eq!(history.undo_len(), 0, "a refused edit is not recorded");
}

#[test]
fn the_world_round_trips_bit_for_bit() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let id = scene.allocate_id();
    history
        .execute(
            &mut scene,
            AddNode::new(id, "Cube", NodeKind::Mesh(PrimitiveKind::Cube)),
        )
        .unwrap();
    history
        .execute(&mut scene, SetWorld::new(custom()))
        .unwrap();
    let text = scene_to_json(&scene).unwrap();
    let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["version"], PROJECT_VERSION);
    assert_eq!(doc["scene"]["world"]["seed"], 4_000_000_000_123u64);
    let back = scene_from_json(&text).unwrap();
    assert_eq!(*back.world(), custom());
    assert_eq!(scene_to_json(&back).unwrap(), text);
    assert_eq!(lighting(back.world()), lighting(&custom()));
}

#[test]
fn older_files_get_the_default_world() {
    let text = scene_to_json(&Scene::new()).unwrap();
    let mut doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    doc["version"] = 6.into();
    doc["scene"].as_object_mut().unwrap().remove("world");
    let scene = scene_from_json(&doc.to_string()).unwrap();
    assert_eq!(*scene.world(), WorldParams::default());
}

#[test]
fn a_partial_world_keeps_defaults_and_a_bad_one_is_rejected() {
    let text = scene_to_json(&Scene::new()).unwrap();
    let mut doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    doc["scene"]["world"] = serde_json::json!({ "seed": 7, "star_density": 0.0 });
    let scene = scene_from_json(&doc.to_string()).unwrap();
    assert_eq!(scene.world().seed, 7);
    assert_eq!(scene.world().star_density, 0.0);
    assert_eq!(
        scene.world().nebula_scale,
        WorldParams::default().nebula_scale
    );

    doc["scene"]["world"] = serde_json::json!({ "nebula_scale": 100.0 });
    let err = scene_from_json(&doc.to_string()).unwrap_err().to_string();
    assert!(err.contains("nebula_scale"), "{err}");
    doc["scene"]["world"] = serde_json::json!({ "palette": [[0, 0, 0], [0, 0, 0]] });
    assert!(
        scene_from_json(&doc.to_string()).is_err(),
        "palette needs three colours"
    );
}

/// Writes a demo project (a ship and a robot under a custom sky) to `$SPACE3D_DEMO_OUT`:
/// `SPACE3D_DEMO_OUT=/tmp/monde.s3d cargo test -p space3d-core --test world -- --ignored`.
#[test]
#[ignore = "writes a file"]
fn write_the_demo_project() {
    use glam::DVec3;
    use space3d_core::{Recipe, SetTransform, Transform, generate_mesh};
    let Some(out) = std::env::var_os("SPACE3D_DEMO_OUT") else {
        return;
    };
    let (mut scene, mut history) = (Scene::new(), History::default());
    for (generator, name, at) in [("ship", "Ship", -3.0), ("robot", "Robot", 4.0)] {
        let recipe = Recipe::new(generator, 3).unwrap();
        let id = scene.allocate_id();
        let mesh = generate_mesh(&recipe).unwrap();
        let add = AddNode::new(id, name, NodeKind::Mesh(PrimitiveKind::Cube))
            .with_generated(recipe, mesh);
        history.execute(&mut scene, add).unwrap();
        let moved = Transform::from_translation(DVec3::new(at, 0.0, 0.0));
        history
            .execute(
                &mut scene,
                SetTransform::from_to(id, Transform::IDENTITY, moved),
            )
            .unwrap();
    }
    let world = WorldParams {
        seed: 7,
        star_density: 0.5,
        nebula_amount: 0.8,
        ..WorldParams::default()
    };
    history.execute(&mut scene, SetWorld::new(world)).unwrap();
    std::fs::write(out, scene_to_json(&scene).unwrap()).unwrap();
}
