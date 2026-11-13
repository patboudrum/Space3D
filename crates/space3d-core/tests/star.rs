//! Stars in the scene (P4.6): added with a node, edited by one undoable command, saved in
//! format v11, and refused when inconsistent.

use glam::DVec3;
use serde_json::{Value, json};
use space3d_core::{
    AddNode, History, NodeId, NodeKind, PROJECT_VERSION, PlanetKind, PlanetParams, PrimitiveKind,
    ProjectError, Scene, SceneError, SetStar, StarKind, StarParams, Transform, scene_from_json,
    scene_to_json,
};

const SPHERE: NodeKind = NodeKind::Mesh(PrimitiveKind::Sphere);

fn custom() -> StarParams {
    StarParams {
        seed: 4_000_000_000_321,
        temperature: 9100.0,
        intensity: 3.5,
        granulation: 0.25,
        corona: 0.9,
        flare: 0.45,
        ghosts: 7,
        streaks: 3,
        streak_length: 0.8,
        halo: 0.15,
        dispersion: 0.95,
    }
}

fn with_star(star: StarParams) -> (Scene, History, NodeId) {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let id = scene.allocate_id();
    let add = AddNode::new(id, "Star", SPHERE)
        .with_star(star)
        .with_transform(Transform {
            scale: DVec3::splat(2.0),
            ..Transform::IDENTITY
        });
    history.execute(&mut scene, add).unwrap();
    (scene, history, id)
}

fn star(scene: &Scene, id: NodeId) -> Option<StarParams> {
    scene.node(id).unwrap().star
}

#[test]
fn a_star_node_keeps_its_sphere_and_its_parameters() {
    let (scene, _, id) = with_star(custom());
    assert_eq!(star(&scene, id), Some(custom()));
    assert!(scene.node(id).unwrap().planet.is_none());
    assert!(
        scene.node(id).unwrap().mesh().is_some(),
        "gizmo and picking"
    );
}

#[test]
fn adding_and_editing_are_undoable() {
    let (mut scene, mut history, id) = with_star(custom());
    let reroll = custom().reroll();
    history
        .execute(&mut scene, SetStar::new(id, reroll))
        .unwrap();
    assert_eq!(star(&scene, id), Some(reroll));
    history.undo(&mut scene).unwrap();
    assert_eq!(star(&scene, id), Some(custom()));
    history.redo(&mut scene).unwrap();
    assert_eq!(star(&scene, id), Some(reroll));
    history.undo(&mut scene).unwrap();
    history.undo(&mut scene).unwrap();
    assert!(scene.node(id).is_none());
}

#[test]
fn bad_edits_are_refused_without_a_trace() {
    let (mut scene, mut history, id) = with_star(custom());
    let steps = history.undo_len();
    let bad = StarParams {
        ghosts: 99,
        ..custom()
    };
    let err = history
        .execute(&mut scene, SetStar::new(id, bad))
        .unwrap_err();
    assert!(
        matches!(&err, SceneError::InvalidStar(m) if m.contains("ghosts")),
        "{err}"
    );

    let plain = scene.allocate_id();
    history
        .execute(&mut scene, AddNode::new(plain, "Ball", SPHERE))
        .unwrap();
    let err = history
        .execute(&mut scene, SetStar::new(plain, custom()))
        .unwrap_err();
    assert_eq!(err, SceneError::NotAStar(plain));
    assert!(scene.node(plain).unwrap().star.is_none());
    assert_eq!(
        history.undo_len(),
        steps + 1,
        "only the sphere was recorded"
    );
    assert_eq!(star(&scene, id), Some(custom()));
}

#[test]
fn an_invalid_star_a_group_star_or_a_planet_star_is_refused() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let id = scene.allocate_id();
    let bad = StarParams {
        temperature: f32::NAN,
        ..custom()
    };
    let add = AddNode::new(id, "S", SPHERE).with_star(bad);
    assert!(matches!(
        history.execute(&mut scene, add),
        Err(SceneError::InvalidStar(_))
    ));
    let add = AddNode::new(id, "S", NodeKind::Group).with_star(custom());
    assert_eq!(
        history.execute(&mut scene, add),
        Err(SceneError::NotAMesh(id))
    );
    let add = AddNode::new(id, "S", SPHERE)
        .with_planet(PlanetParams::new(PlanetKind::Gas, 1))
        .with_star(custom());
    assert!(history.execute(&mut scene, add).is_err(), "never both");
    assert!(scene.node(id).is_none());
}

#[test]
fn the_project_round_trips_every_preset_in_format_v11() {
    for kind in StarKind::ALL {
        let params = StarParams {
            halo: 0.123,
            ..StarParams::new(kind, 77).reroll()
        };
        let (scene, _, id) = with_star(params);
        let text = scene_to_json(&scene).unwrap();
        let doc: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(doc["version"], PROJECT_VERSION);
        assert!(doc["scene"]["nodes"][0]["star"].is_object());
        let back = scene_from_json(&text).unwrap();
        assert_eq!(star(&back, id), Some(params), "{kind:?}");
        assert_eq!(scene_to_json(&back).unwrap(), text, "stable");
    }
    let (scene, _, id) = with_star(custom());
    let back = scene_from_json(&scene_to_json(&scene).unwrap()).unwrap();
    assert_eq!(star(&back, id), Some(custom()));
}

fn document(version: u32, star: Value, kind: &str, extra: Value) -> String {
    let mut node = json!({
        "id": 0, "parent": null, "name": "S", "kind": kind,
        "translation": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0, 1.0],
        "scale": [1.0, 1.0, 1.0], "star": star
    });
    if let Some(extra) = extra.as_object() {
        node.as_object_mut().unwrap().extend(extra.clone());
    }
    json!({
        "format": "space3d-project", "version": version,
        "scene": { "next_id": 1, "nodes": [node] }
    })
    .to_string()
}

#[test]
fn a_partial_star_gets_the_sun_defaults_and_a_bad_one_is_refused() {
    let partial =
        scene_from_json(&document(11, json!({ "seed": 3 }), "sphere", json!({}))).unwrap();
    let id = partial.children(None)[0];
    assert_eq!(star(&partial, id), Some(StarParams::new(StarKind::Sun, 3)));

    let invalid = |star: Value, kind: &str, extra: Value| {
        matches!(
            scene_from_json(&document(11, star, kind, extra)),
            Err(ProjectError::Invalid(_))
        )
    };
    assert!(
        invalid(json!({ "temperature": 5.0 }), "sphere", json!({})),
        "out of range"
    );
    assert!(
        invalid(json!({ "ghosts": 50 }), "sphere", json!({})),
        "too many ghosts"
    );
    assert!(invalid(json!({}), "cube", json!({})), "a star is a sphere");
    assert!(invalid(json!({}), "group", json!({})), "not a group");
    assert!(
        invalid(json!({}), "sphere", json!({ "planet": { "kind": "gas" } })),
        "never a planet too"
    );
}

#[test]
fn a_version_10_project_still_loads() {
    let text = json!({
        "format": "space3d-project", "version": 10,
        "scene": { "next_id": 1, "nodes": [{
            "id": 0, "parent": null, "name": "P", "kind": "sphere",
            "translation": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0, 1.0],
            "scale": [1.0, 1.0, 1.0], "planet": { "kind": "gas", "seed": 3 }
        }] }
    })
    .to_string();
    let scene = scene_from_json(&text).unwrap();
    let node = scene.node(scene.children(None)[0]).unwrap();
    assert!(node.planet.is_some() && node.star.is_none());
}

/// Writes a demo project (a ringed giant with a moon, a blue giant behind it, a sun and a red
/// dwarf off to the side) to `$SPACE3D_DEMO_OUT`:
/// `SPACE3D_DEMO_OUT=/tmp/etoiles.s3d cargo test -p space3d-core --test star -- --ignored`.
#[test]
#[ignore = "writes a file"]
fn write_the_demo_project() {
    use glam::DQuat;
    let Some(out) = std::env::var_os("SPACE3D_DEMO_OUT") else {
        return;
    };
    let (mut scene, mut history) = (Scene::new(), History::default());
    for (kind, at, radius) in [
        (StarKind::BlueGiant, (-5.6, -3.1, -14.0), 1.2),
        (StarKind::Sun, (-15.1, -1.0, -11.4), 1.4),
        (StarKind::RedDwarf, (-0.6, -8.8, -11.4), 0.9),
    ] {
        let id = scene.allocate_id();
        let add = AddNode::new(id, kind.id(), SPHERE)
            .with_star(StarParams::new(kind, 17))
            .with_transform(Transform {
                translation: DVec3::new(at.0, at.1, at.2),
                scale: DVec3::splat(radius),
                ..Transform::IDENTITY
            });
        history.execute(&mut scene, add).unwrap();
    }
    let ringed = PlanetParams {
        ring: 0.9,
        ..PlanetParams::new(PlanetKind::Gas, 11)
    };
    let id = scene.allocate_id();
    let add = AddNode::new(id, "gas", SPHERE)
        .with_planet(ringed)
        .with_transform(Transform {
            translation: DVec3::new(0.0, 1.3, 0.0),
            rotation: DQuat::from_rotation_z(0.45),
            scale: DVec3::splat(1.3),
        });
    history.execute(&mut scene, add).unwrap();
    let moon = scene.allocate_id();
    let add = AddNode::new(moon, "moon", SPHERE)
        .with_planet(PlanetParams::new(PlanetKind::Moon, 8))
        .with_transform(Transform {
            translation: DVec3::new(-2.5, 1.8, 1.2),
            scale: DVec3::splat(0.35),
            ..Transform::IDENTITY
        });
    history.execute(&mut scene, add).unwrap();
    std::fs::write(out, scene_to_json(&scene).unwrap()).unwrap();
}

#[test]
fn the_format_version_is_at_least_the_one_that_introduced_stars() {
    let text = scene_to_json(&Scene::new()).unwrap();
    let doc: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["version"], PROJECT_VERSION);
    const { assert!(PROJECT_VERSION >= 11) };
}
