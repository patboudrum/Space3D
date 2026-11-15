//! The fog (P5.5): one undoable command, saved in format v16, older files load without fog and
//! inconsistent ones are refused.

use serde_json::{Value, json};
use space3d_core::{
    FogNoise, FogParams, History, PROJECT_VERSION, ProjectError, Scene, SceneError, SetFog,
    scene_from_json, scene_to_json,
};

fn custom() -> FogParams {
    FogParams {
        enabled: true,
        color: [0.9, 0.5, 0.2],
        visibility: 320.5,
        height: 12.25,
        base: -3.5,
        glow: 1.25,
        sky: 0.4,
        rays: 0.75,
        noise: FogNoise {
            amount: 0.6,
            scale: 12.5,
            octaves: 3,
            seed: 42,
        },
    }
}

#[test]
fn a_new_scene_has_no_fog() {
    let fog = *Scene::new().fog();
    assert_eq!(fog, FogParams::default());
    assert!(!fog.enabled);
}

#[test]
fn the_fog_is_one_undo_step_and_validated() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    history.execute(&mut scene, SetFog::new(custom())).unwrap();
    assert_eq!(*scene.fog(), custom());
    history.undo(&mut scene).unwrap();
    assert_eq!(*scene.fog(), FogParams::default());
    history.redo(&mut scene).unwrap();
    assert_eq!(*scene.fog(), custom());

    // A refused value leaves no trace: same fog, same history.
    let depth = history.undo_len();
    for bad in [
        FogParams {
            visibility: 0.0,
            ..custom()
        },
        FogParams {
            sky: 2.0,
            ..custom()
        },
        FogParams {
            glow: f32::NAN,
            ..custom()
        },
    ] {
        assert!(matches!(
            history.execute(&mut scene, SetFog::new(bad)),
            Err(SceneError::InvalidFog(_))
        ));
    }
    assert_eq!(*scene.fog(), custom());
    assert_eq!(history.undo_len(), depth);
}

#[test]
fn the_project_round_trips_the_fog_in_format_v16() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    history.execute(&mut scene, SetFog::new(custom())).unwrap();
    let text = scene_to_json(&scene).unwrap();
    let doc: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["version"], PROJECT_VERSION);
    assert_eq!(doc["scene"]["fog"]["enabled"], true);
    assert_eq!(doc["scene"]["fog"]["noise"]["octaves"], 3);
    let back = scene_from_json(&text).unwrap();
    assert_eq!(*back.fog(), custom());
    assert_eq!(scene_to_json(&back).unwrap(), text, "stable");
}

fn document(version: u32, scene_extra: Value) -> String {
    let mut scene = json!({ "next_id": 0, "nodes": [] });
    scene.as_object_mut().unwrap().extend(
        scene_extra
            .as_object()
            .expect("an object")
            .iter()
            .map(|(k, v)| (k.clone(), v.clone())),
    );
    json!({ "format": "space3d-project", "version": version, "scene": scene }).to_string()
}

#[test]
fn a_version_15_file_loads_without_fog() {
    let scene = scene_from_json(&document(15, json!({}))).unwrap();
    assert_eq!(*scene.fog(), FogParams::default());
}

#[test]
fn a_partial_fog_gets_defaults_and_a_bad_one_is_refused() {
    let partial = scene_from_json(&document(16, json!({ "fog": { "enabled": true } }))).unwrap();
    assert_eq!(
        *partial.fog(),
        FogParams {
            enabled: true,
            ..FogParams::default()
        }
    );
    for bad in [
        json!({ "visibility": -5.0 }),
        json!({ "height": 0.0 }),
        json!({ "color": [2.0, 0.0, 0.0] }),
        json!({ "glow": 50.0 }),
        json!({ "rays": 2.0 }),
        json!({ "noise": { "amount": 1.5 } }),
        json!({ "noise": { "octaves": 9 } }),
        json!({ "noise": { "scale": 0.0 } }),
    ] {
        assert!(
            matches!(
                scene_from_json(&document(16, json!({ "fog": bad }))),
                Err(ProjectError::Invalid(_))
            ),
            "{bad}"
        );
    }
}

#[test]
fn a_fog_written_before_the_noise_loads_without_noise() {
    let old = json!({ "fog": { "enabled": true, "visibility": 80.0 } });
    let scene = scene_from_json(&document(16, old)).unwrap();
    assert_eq!(scene.fog().noise, FogNoise::default());
    let partial = json!({ "fog": { "noise": { "amount": 0.5 } } });
    let scene = scene_from_json(&document(16, partial)).unwrap();
    let noise = scene.fog().noise;
    assert_eq!(
        (noise.amount, noise.scale),
        (0.5, FogNoise::default().scale)
    );
}

/// Writes a demo project to `$SPACE3D_DEMO_OUT`: an avenue of towers receding from the default
/// camera over a big ground slab, a low sun and a 14 mm lens (so the horizon is in the picture),
/// with a pale haze:
/// `SPACE3D_DEMO_OUT=/tmp/brume.s3d cargo test -p space3d-core --test fog -- --ignored`
/// (add `SPACE3D_DEMO_CLEAR=1` for the same scene without fog).
#[test]
#[ignore = "writes a file"]
fn write_the_demo_project() {
    use glam::{DQuat, DVec3};
    use space3d_core::{
        AddMaterial, AddNode, LensParams, LightKind, LightParams, Material, MaterialTarget,
        NodeKind, PrimitiveKind, SetLens, Transform,
    };
    let Some(out) = std::env::var_os("SPACE3D_DEMO_OUT") else {
        return;
    };
    let (mut scene, mut history) = (Scene::new(), History::default());
    // The default camera: target (0, 1, 0), 7 units away, yaw 0.6, pitch 0.45.
    let (sy, cy, sp, cp) = (0.6f64.sin(), 0.6f64.cos(), 0.45f64.sin(), 0.45f64.cos());
    let eye = DVec3::new(0.0, 1.0, 0.0) + DVec3::new(cp * sy, sp, cp * cy) * 7.0;
    let ahead = DVec3::new(-sy, 0.0, -cy).normalize();
    let side = ahead.cross(DVec3::Y).normalize();
    let mut put = |name: &str, centre: DVec3, scale: DVec3, colour: [f32; 3], metallic: f32| {
        let node = scene.allocate_id();
        let add = AddNode::new(node, name, NodeKind::Mesh(PrimitiveKind::Cube)).with_transform(
            Transform {
                translation: centre,
                scale,
                ..Transform::IDENTITY
            },
        );
        history.execute(&mut scene, add).unwrap();
        let id = scene.allocate_material_id();
        let mut material = Material::new(name);
        material.base_color = colour;
        material.metallic = metallic;
        material.roughness = 0.6;
        let add = AddMaterial::new(id, material).assigned_to(MaterialTarget::object(node));
        history.execute(&mut scene, add).unwrap();
    };
    put(
        "Sol",
        DVec3::new(0.0, -0.5, 0.0),
        DVec3::new(3000.0, 0.5, 3000.0),
        [0.18, 0.15, 0.12],
        0.0,
    );
    for (i, distance) in [10.0, 18.0, 30.0, 50.0, 85.0, 140.0, 230.0, 380.0]
        .into_iter()
        .enumerate()
    {
        for (j, lateral) in [-9.0, 9.0].into_iter().enumerate() {
            let height = 10.0 + 4.0 * ((i * 2 + j) % 3) as f64;
            let at = DVec3::new(eye.x, 0.0, eye.z) + ahead * distance + side * lateral * 1.3;
            put(
                "Tour",
                DVec3::new(at.x, height, at.z),
                DVec3::new(2.5, height, 2.5),
                [0.35, 0.37, 0.42],
                0.3,
            );
        }
    }
    let node = scene.allocate_id();
    let sun = AddNode::new(node, "Soleil", NodeKind::Group)
        .with_light(LightParams {
            intensity: 2.0,
            ..LightParams::new(LightKind::Sun)
        })
        .with_transform(Transform {
            translation: DVec3::new(0.0, 20.0, 0.0),
            rotation: DQuat::from_euler(
                glam::EulerRot::YXZ,
                0.6 + std::f64::consts::PI,
                -0.12,
                0.0,
            ),
            ..Transform::IDENTITY
        });
    history.execute(&mut scene, sun).unwrap();
    let lens = LensParams {
        focal_mm: 14.0,
        ..LensParams::default()
    };
    history.execute(&mut scene, SetLens::new(lens)).unwrap();
    if std::env::var_os("SPACE3D_DEMO_CLEAR").is_none() {
        let fog = FogParams {
            enabled: true,
            color: [0.62, 0.70, 0.82],
            visibility: 160.0,
            height: 18.0,
            glow: 1.0,
            ..FogParams::default()
        };
        history.execute(&mut scene, SetFog::new(fog)).unwrap();
    }
    std::fs::write(out, scene_to_json(&scene).unwrap()).unwrap();
}
