//! Local volumes of haze (P7.3): a group node added with its medium, edited by one undoable
//! command, saved in format v20, and refused when inconsistent.

use glam::DVec3;
use serde_json::{Value, json};
use space3d_core::{
    AddNode, FogNoise, History, LightKind, LightParams, NodeId, NodeKind, PROJECT_VERSION,
    PrimitiveKind, ProjectError, Scene, SceneError, SetVolume, Transform, VolumeParams,
    VolumeShape, scene_from_json, scene_to_json,
};

fn custom() -> VolumeParams {
    VolumeParams {
        shape: VolumeShape::Box,
        density: 0.37,
        color: [0.9, 0.5, 0.25],
        glow: 1.25,
        edge: 0.35,
        noise: FogNoise {
            amount: 0.6,
            scale: 7.5,
            octaves: 2,
            seed: 41,
        },
    }
}

fn with_volume(volume: VolumeParams) -> (Scene, History, NodeId) {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let id = scene.allocate_id();
    let add = AddNode::new(id, "Haze", NodeKind::Group)
        .with_volume(volume)
        .with_transform(Transform {
            scale: DVec3::new(4.0, 1.0, 2.0),
            ..Transform::IDENTITY
        });
    history.execute(&mut scene, add).unwrap();
    (scene, history, id)
}

fn volume(scene: &Scene, id: NodeId) -> Option<VolumeParams> {
    scene.node(id).unwrap().volume
}

#[test]
fn a_volume_is_a_group_that_keeps_its_medium() {
    let (scene, _, id) = with_volume(custom());
    assert_eq!(volume(&scene, id), Some(custom()));
    assert_eq!(scene.volumes(), vec![(id, custom())]);
}

#[test]
fn adding_and_editing_are_undoable() {
    let (mut scene, mut history, id) = with_volume(custom());
    let smoke = VolumeParams {
        color: [0.0; 3],
        ..VolumeParams::default()
    };
    history
        .execute(&mut scene, SetVolume::new(id, smoke))
        .unwrap();
    assert_eq!(volume(&scene, id), Some(smoke));
    history.undo(&mut scene).unwrap();
    assert_eq!(volume(&scene, id), Some(custom()));
    history.redo(&mut scene).unwrap();
    assert_eq!(volume(&scene, id), Some(smoke));
    history.undo(&mut scene).unwrap();
    history.undo(&mut scene).unwrap();
    assert!(scene.volumes().is_empty());
}

#[test]
fn bad_edits_are_refused_without_a_trace() {
    let (mut scene, mut history, id) = with_volume(custom());
    let steps = history.undo_len();
    let bad = VolumeParams {
        density: -1.0,
        ..custom()
    };
    let err = history
        .execute(&mut scene, SetVolume::new(id, bad))
        .unwrap_err();
    assert!(
        matches!(&err, SceneError::InvalidVolume(m) if m.contains("density")),
        "{err}"
    );

    let plain = scene.allocate_id();
    history
        .execute(&mut scene, AddNode::new(plain, "Empty", NodeKind::Group))
        .unwrap();
    let err = history
        .execute(&mut scene, SetVolume::new(plain, custom()))
        .unwrap_err();
    assert_eq!(err, SceneError::NotAVolume(plain));
    assert!(scene.node(plain).unwrap().volume.is_none());
    assert_eq!(history.undo_len(), steps + 1, "only the group was recorded");
    assert_eq!(volume(&scene, id), Some(custom()));
}

#[test]
fn an_invalid_a_mesh_or_a_light_volume_is_refused() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let id = scene.allocate_id();
    let bad = VolumeParams {
        glow: f32::NAN,
        ..custom()
    };
    let add = AddNode::new(id, "V", NodeKind::Group).with_volume(bad);
    assert!(matches!(
        history.execute(&mut scene, add),
        Err(SceneError::InvalidVolume(_))
    ));
    let add = AddNode::new(id, "V", NodeKind::Mesh(PrimitiveKind::Cube)).with_volume(custom());
    assert!(matches!(
        history.execute(&mut scene, add),
        Err(SceneError::InvalidVolume(_))
    ));
    let add = AddNode::new(id, "V", NodeKind::Group)
        .with_light(LightParams::new(LightKind::Point))
        .with_volume(custom());
    assert!(history.execute(&mut scene, add).is_err(), "never both");
    assert!(scene.node(id).is_none());
}

#[test]
fn the_project_round_trips_every_shape_in_format_v20() {
    for shape in VolumeShape::ALL {
        let params = VolumeParams { shape, ..custom() };
        let (scene, _, id) = with_volume(params);
        let text = scene_to_json(&scene).unwrap();
        let doc: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(doc["version"], PROJECT_VERSION);
        assert_eq!(doc["scene"]["nodes"][0]["volume"]["shape"], shape.id());
        let back = scene_from_json(&text).unwrap();
        assert_eq!(volume(&back, id), Some(params), "{shape:?}");
        assert_eq!(scene_to_json(&back).unwrap(), text, "stable");
    }
}

fn document(version: u32, volume: Value, kind: &str, extra: Value) -> String {
    let mut node = json!({
        "id": 0, "parent": null, "name": "V", "kind": kind,
        "translation": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0, 1.0],
        "scale": [1.0, 1.0, 1.0], "volume": volume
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
fn a_partial_volume_gets_the_defaults_and_a_bad_one_is_refused() {
    let partial =
        scene_from_json(&document(20, json!({ "shape": "box" }), "group", json!({}))).unwrap();
    let id = partial.children(None)[0];
    assert_eq!(
        volume(&partial, id),
        Some(VolumeParams {
            shape: VolumeShape::Box,
            ..VolumeParams::default()
        })
    );

    let invalid = |volume: Value, kind: &str, extra: Value| {
        matches!(
            scene_from_json(&document(20, volume, kind, extra)),
            Err(ProjectError::Invalid(_))
        )
    };
    let sphere = json!({ "shape": "sphere" });
    assert!(invalid(json!({ "shape": "torus" }), "group", json!({})));
    assert!(invalid(
        json!({ "shape": "box", "density": 0.0 }),
        "group",
        json!({})
    ));
    assert!(invalid(
        json!({ "shape": "box", "color": [0.0, 2.0, 0.0] }),
        "group",
        json!({})
    ));
    assert!(invalid(
        json!({ "shape": "box", "edge": 1.5 }),
        "group",
        json!({})
    ));
    assert!(invalid(
        json!({ "shape": "box", "noise": { "octaves": 0 } }),
        "group",
        json!({})
    ));
    assert!(invalid(sphere.clone(), "cube", json!({})), "not a mesh");
    assert!(
        invalid(sphere, "group", json!({ "light": { "kind": "point" } })),
        "never a light too"
    );
}

#[test]
fn a_volume_written_before_the_edge_and_the_noise_loads_plain() {
    let old = json!({ "shape": "sphere", "density": 0.2, "color": [1.0, 1.0, 1.0], "glow": 0.5 });
    let scene = scene_from_json(&document(20, old, "group", json!({}))).unwrap();
    let id = scene.children(None)[0];
    let v = volume(&scene, id).unwrap();
    assert_eq!((v.edge, v.noise), (0.0, FogNoise::default()));
    assert!(!v.is_heterogeneous());
    // A noise with only some of its fields keeps the pattern's defaults for the others.
    let some = json!({ "shape": "sphere", "noise": { "amount": 0.5 } });
    let scene = scene_from_json(&document(20, some, "group", json!({}))).unwrap();
    let noise = volume(&scene, scene.children(None)[0]).unwrap().noise;
    assert_eq!(
        noise,
        FogNoise {
            amount: 0.5,
            ..FogNoise::default()
        }
    );
}

#[test]
fn a_version_19_project_still_loads() {
    let text = json!({
        "format": "space3d-project", "version": 19,
        "scene": { "next_id": 1, "nodes": [{
            "id": 0, "parent": null, "name": "G", "kind": "group",
            "translation": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0, 1.0],
            "scale": [1.0, 1.0, 1.0]
        }] }
    })
    .to_string();
    let scene = scene_from_json(&text).unwrap();
    assert!(scene.volumes().is_empty());
    let doc: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    assert_eq!(doc["version"], PROJECT_VERSION);
    assert!(doc["scene"]["nodes"][0].get("volume").is_none());
}
