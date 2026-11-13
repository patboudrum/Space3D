//! Planets in the scene (P4.2): added with a node, edited by one undoable command, saved in
//! format v10, and refused when inconsistent.

use glam::{DQuat, DVec3};
use serde_json::{Value, json};
use space3d_core::{
    AddNode, History, NodeKind, PROJECT_VERSION, PlanetKind, PlanetParams, PrimitiveKind,
    ProjectError, Scene, SceneError, SetPlanet, Transform, scene_from_json, scene_to_json,
};

const SPHERE: NodeKind = NodeKind::Mesh(PrimitiveKind::Sphere);

fn custom() -> PlanetParams {
    PlanetParams {
        seed: 4_000_000_000_123,
        scale: 3.25,
        relief: 0.8,
        coverage: 0.35,
        caps: 0.9,
        atmosphere: 0.75,
        atmosphere_color: [0.9, 0.4, 0.1],
        clouds: 0.65,
        city_lights: 0.85,
        palette: [[0.9, 0.1, 0.2], [0.1, 0.8, 0.3], [0.2, 0.3, 0.95]],
        ..PlanetParams::new(PlanetKind::Terrestrial, 0)
    }
}

fn with_planet(planet: PlanetParams) -> (Scene, History, space3d_core::NodeId) {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let id = scene.allocate_id();
    let add = AddNode::new(id, "Planet", SPHERE)
        .with_planet(planet)
        .with_transform(Transform {
            scale: DVec3::splat(3.0),
            ..Transform::IDENTITY
        });
    history.execute(&mut scene, add).unwrap();
    (scene, history, id)
}

fn planet(scene: &Scene, id: space3d_core::NodeId) -> Option<PlanetParams> {
    scene.node(id).unwrap().planet
}

#[test]
fn a_planet_node_keeps_its_sphere_and_its_parameters() {
    let (scene, _, id) = with_planet(custom());
    assert_eq!(planet(&scene, id), Some(custom()));
    assert!(
        scene.node(id).unwrap().mesh().is_some(),
        "selection and gizmo use the sphere"
    );
}

#[test]
fn adding_is_one_undo_step() {
    let (mut scene, mut history, id) = with_planet(custom());
    history.undo(&mut scene).unwrap();
    assert!(scene.node(id).is_none());
    history.redo(&mut scene).unwrap();
    assert_eq!(planet(&scene, id), Some(custom()));
}

#[test]
fn set_planet_undoes_and_redoes() {
    let (mut scene, mut history, id) = with_planet(custom());
    let reroll = custom().reroll();
    history
        .execute(&mut scene, SetPlanet::new(id, reroll))
        .unwrap();
    assert_eq!(planet(&scene, id), Some(reroll));
    history.undo(&mut scene).unwrap();
    assert_eq!(planet(&scene, id), Some(custom()));
    history.redo(&mut scene).unwrap();
    assert_eq!(planet(&scene, id), Some(reroll));
}

#[test]
fn bad_edits_are_refused_without_a_trace() {
    let (mut scene, mut history, id) = with_planet(custom());
    let steps = history.undo_len();
    let bad = PlanetParams {
        relief: 2.0,
        ..custom()
    };
    let err = history
        .execute(&mut scene, SetPlanet::new(id, bad))
        .unwrap_err();
    assert!(
        matches!(&err, SceneError::InvalidPlanet(m) if m.contains("relief")),
        "{err}"
    );

    let plain = scene.allocate_id();
    history
        .execute(&mut scene, AddNode::new(plain, "Ball", SPHERE))
        .unwrap();
    let steps = steps + 1;
    let err = history
        .execute(&mut scene, SetPlanet::new(plain, custom()))
        .unwrap_err();
    assert_eq!(err, SceneError::NotAPlanet(plain));
    assert!(
        scene.node(plain).unwrap().planet.is_none(),
        "an ordinary sphere stays one"
    );

    let missing = scene.allocate_id();
    let err = history
        .execute(&mut scene, SetPlanet::new(missing, custom()))
        .unwrap_err();
    assert_eq!(err, SceneError::NotFound(missing));
    assert_eq!(history.undo_len(), steps, "refused edits are not recorded");
    assert_eq!(planet(&scene, id), Some(custom()));
}

#[test]
fn adding_an_invalid_planet_or_a_planet_group_is_refused() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let id = scene.allocate_id();
    let bad = PlanetParams {
        scale: f32::NAN,
        ..custom()
    };
    let add = AddNode::new(id, "P", SPHERE).with_planet(bad);
    assert!(matches!(
        history.execute(&mut scene, add),
        Err(SceneError::InvalidPlanet(_))
    ));
    let add = AddNode::new(id, "P", NodeKind::Group).with_planet(custom());
    assert_eq!(
        history.execute(&mut scene, add),
        Err(SceneError::NotAMesh(id))
    );
    assert!(scene.node(id).is_none());
}

#[test]
fn the_project_round_trips_every_kind_in_format_v10() {
    for kind in PlanetKind::ALL {
        let params = PlanetParams {
            relief: 0.123,
            ring: 0.7,
            ring_inner: 1.4,
            ring_outer: 3.1,
            ring_color: [0.9, 0.8, 0.1],
            ..PlanetParams::new(kind, 99).reroll()
        };
        let (scene, _, id) = with_planet(params);
        let text = scene_to_json(&scene).unwrap();
        let doc: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(doc["version"], PROJECT_VERSION);
        assert_eq!(PROJECT_VERSION, 10);
        assert_eq!(doc["scene"]["nodes"][0]["planet"]["kind"], kind.id());
        let back = scene_from_json(&text).unwrap();
        assert_eq!(planet(&back, id), Some(params), "{kind:?}");
        assert_eq!(scene_to_json(&back).unwrap(), text, "stable");
    }
}

fn document(planet: Value, kind: &str) -> String {
    json!({
        "format": "space3d-project", "version": 10,
        "scene": { "next_id": 1, "nodes": [{
            "id": 0, "parent": null, "name": "P", "kind": kind,
            "translation": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0, 1.0],
            "scale": [1.0, 1.0, 1.0], "planet": planet
        }] }
    })
    .to_string()
}

#[test]
fn a_partial_planet_gets_defaults_and_a_bad_one_is_refused() {
    let partial =
        scene_from_json(&document(json!({ "kind": "gas", "seed": 3 }), "sphere")).unwrap();
    let id = partial.children(None)[0];
    assert_eq!(
        planet(&partial, id),
        Some(PlanetParams::new(PlanetKind::Gas, 3))
    );

    let invalid = |planet: Value, kind: &str| {
        matches!(
            scene_from_json(&document(planet, kind)),
            Err(ProjectError::Invalid(_))
        )
    };
    assert!(invalid(json!({ "kind": "star" }), "sphere"), "unknown kind");
    assert!(
        invalid(json!({ "kind": "gas", "scale": 99.0 }), "sphere"),
        "out of range"
    );
    assert!(
        invalid(json!({ "kind": "gas" }), "cube"),
        "a planet must be a sphere"
    );
    assert!(invalid(json!({ "kind": "gas" }), "group"), "not a group");
    assert!(
        invalid(json!({ "kind": "gas", "atmosphere": 3.0 }), "sphere"),
        "atmosphere out of range"
    );
    assert!(
        invalid(json!({ "kind": "gas", "clouds": -1.0 }), "sphere"),
        "clouds out of range"
    );
    assert!(
        invalid(json!({ "kind": "gas", "ring": 2.0 }), "sphere"),
        "ring out of range"
    );
    assert!(
        invalid(
            json!({ "kind": "gas", "ring_inner": 2.0, "ring_outer": 2.05 }),
            "sphere"
        ),
        "a ring needs some width"
    );
}

#[test]
fn a_version_9_planet_has_no_ring_and_a_moon_is_a_kind() {
    let (scene, _, id) = with_planet(custom());
    let mut doc: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    doc["version"] = json!(9);
    let node = doc["scene"]["nodes"][0]["planet"].as_object_mut().unwrap();
    for field in ["ring", "ring_inner", "ring_outer", "ring_color"] {
        node.remove(field);
    }
    let old = planet(&scene_from_json(&doc.to_string()).unwrap(), id).unwrap();
    assert_eq!(old.ring, 0.0, "no ring appears on an old planet");
    assert_eq!(old.palette, custom().palette);
    assert_eq!(PlanetKind::from_id("moon"), Some(PlanetKind::Moon));
}

#[test]
fn a_version_8_planet_keeps_its_look_without_atmosphere() {
    let (scene, _, id) = with_planet(custom());
    let mut doc: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    doc["version"] = json!(8);
    let node = doc["scene"]["nodes"][0]["planet"].as_object_mut().unwrap();
    for field in ["atmosphere", "atmosphere_color", "clouds", "city_lights"] {
        node.remove(field);
    }
    let back = scene_from_json(&doc.to_string()).unwrap();
    let old = planet(&back, id).unwrap();
    assert_eq!(
        (old.atmosphere, old.clouds, old.city_lights),
        (0.0, 0.0, 0.0),
        "nothing new appears on an old planet"
    );
    assert_eq!(old.palette, custom().palette, "the rest is untouched");
    // The same fields missing from a version 9 file mean the usual values of the kind.
    doc["version"] = json!(9);
    let fresh = planet(&scene_from_json(&doc.to_string()).unwrap(), id).unwrap();
    assert_eq!(
        fresh.atmosphere,
        PlanetParams::new(PlanetKind::Terrestrial, 0).atmosphere
    );
}

#[test]
fn a_version_7_file_without_planets_still_loads() {
    let (scene, _, id) = with_planet(custom());
    let mut doc: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    doc["version"] = json!(7);
    doc["scene"]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("planet");
    let back = scene_from_json(&doc.to_string()).unwrap();
    assert_eq!(planet(&back, id), None, "an ordinary sphere");
}

/// Writes a demo project (a planet of each kind, a ringed giant and its moon) to
/// `$SPACE3D_DEMO_OUT`:
/// `SPACE3D_DEMO_OUT=/tmp/planetes.s3d cargo test -p space3d-core --test planet -- --ignored`.
#[test]
#[ignore = "writes a file"]
fn write_the_demo_project() {
    let Some(out) = std::env::var_os("SPACE3D_DEMO_OUT") else {
        return;
    };
    let (mut scene, mut history) = (Scene::new(), History::default());
    let ringed = PlanetParams {
        ring: 0.9,
        ..PlanetParams::new(PlanetKind::Gas, 11)
    };
    for (planet, at, radius, tilt) in [
        (
            PlanetParams::new(PlanetKind::Terrestrial, 5),
            (-4.2, 1.0, 0.0),
            1.0,
            0.0,
        ),
        (ringed, (0.0, 1.3, 0.0), 1.3, 0.45),
        (
            PlanetParams::new(PlanetKind::Ice, 2),
            (4.2, 1.0, 0.0),
            1.0,
            0.0,
        ),
        (
            PlanetParams::new(PlanetKind::Moon, 8),
            (-2.5, 1.8, 1.2),
            0.35,
            0.0,
        ),
    ] {
        let id = scene.allocate_id();
        let add = AddNode::new(id, planet.kind.id(), SPHERE)
            .with_planet(planet)
            .with_transform(Transform {
                translation: DVec3::new(at.0, at.1, at.2),
                rotation: DQuat::from_rotation_z(tilt),
                scale: DVec3::splat(radius),
            });
        history.execute(&mut scene, add).unwrap();
    }
    std::fs::write(out, scene_to_json(&scene).unwrap()).unwrap();
}
