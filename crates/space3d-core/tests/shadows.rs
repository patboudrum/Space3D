//! The shadows (P6.1): one undoable command, saved in format v17, older files load without
//! shadows and inconsistent ones are refused.

use serde_json::{Value, json};
use space3d_core::{
    History, PROJECT_VERSION, ProjectError, Scene, SceneError, SetShadows, ShadowParams,
    scene_from_json, scene_to_json,
};

fn custom() -> ShadowParams {
    ShadowParams {
        enabled: true,
        resolution: 4096,
        cascades: 3,
        distance: 640.5,
        strength: 0.75,
        softness: 0.25,
        bias: 2.5,
    }
}

#[test]
fn a_new_scene_has_no_shadows() {
    let s = *Scene::new().shadows();
    assert_eq!(s, ShadowParams::default());
    assert!(!s.enabled);
}

#[test]
fn the_shadows_are_one_undo_step_and_validated() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    history
        .execute(&mut scene, SetShadows::new(custom()))
        .unwrap();
    assert_eq!(*scene.shadows(), custom());
    history.undo(&mut scene).unwrap();
    assert_eq!(*scene.shadows(), ShadowParams::default());
    history.redo(&mut scene).unwrap();
    assert_eq!(*scene.shadows(), custom());

    // A refused value leaves no trace: same shadows, same history.
    let depth = history.undo_len();
    for bad in [
        ShadowParams {
            resolution: 1000,
            ..custom()
        },
        ShadowParams {
            cascades: 9,
            ..custom()
        },
        ShadowParams {
            strength: f32::NAN,
            ..custom()
        },
    ] {
        assert!(matches!(
            history.execute(&mut scene, SetShadows::new(bad)),
            Err(SceneError::InvalidShadows(_))
        ));
    }
    assert_eq!(*scene.shadows(), custom());
    assert_eq!(history.undo_len(), depth);
}

#[test]
fn the_project_round_trips_the_shadows_in_format_v17() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    history
        .execute(&mut scene, SetShadows::new(custom()))
        .unwrap();
    let text = scene_to_json(&scene).unwrap();
    let doc: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["version"], PROJECT_VERSION);
    assert_eq!(doc["scene"]["shadows"]["enabled"], true);
    let back = scene_from_json(&text).unwrap();
    assert_eq!(*back.shadows(), custom());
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
fn a_version_16_file_loads_without_shadows() {
    let scene = scene_from_json(&document(16, json!({}))).unwrap();
    assert_eq!(*scene.shadows(), ShadowParams::default());
}

#[test]
fn partial_shadows_get_defaults_and_a_bad_block_is_refused() {
    let partial =
        scene_from_json(&document(17, json!({ "shadows": { "enabled": true } }))).unwrap();
    assert_eq!(
        *partial.shadows(),
        ShadowParams {
            enabled: true,
            ..ShadowParams::default()
        }
    );
    for bad in [
        json!({ "resolution": 100 }),
        json!({ "cascades": 0 }),
        json!({ "distance": -4.0 }),
        json!({ "bias": 100.0 }),
    ] {
        assert!(
            matches!(
                scene_from_json(&document(17, json!({ "shadows": bad }))),
                Err(ProjectError::Invalid(_))
            ),
            "{bad}"
        );
    }
}

/// Writes a demo project to `$SPACE3D_DEMO_OUT`: a ground slab, a few blocks and pillars near the
/// default camera's target and a row of towers receding into the distance, all under the world's
/// key light, with shadows on:
/// `SPACE3D_DEMO_OUT=/tmp/ombres.s3d cargo test -p space3d-core --test shadows -- --ignored`
/// (add `SPACE3D_DEMO_CLEAR=1` for the same scene without shadows, `SPACE3D_DEMO_RAYS=1` for a
/// haze with light shafts, or a number in 0..=1 for their strength).
#[test]
#[ignore = "writes a file"]
fn write_the_demo_project() {
    use glam::DVec3;
    use space3d_core::{
        AddMaterial, AddNode, Material, MaterialTarget, NodeKind, PrimitiveKind, Transform,
    };
    let Some(out) = std::env::var_os("SPACE3D_DEMO_OUT") else {
        return;
    };
    let (mut scene, mut history) = (Scene::new(), History::default());
    let mut put = |name: &str, centre: DVec3, scale: DVec3, colour: [f32; 3]| {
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
        material.roughness = 0.65;
        let add = AddMaterial::new(id, material).assigned_to(MaterialTarget::object(node));
        history.execute(&mut scene, add).unwrap();
    };
    put(
        "Sol",
        DVec3::new(0.0, -0.5, 0.0),
        DVec3::new(2000.0, 0.5, 2000.0),
        [0.30, 0.28, 0.26],
    );
    // Near the target: a block, two pillars and a floating slab.
    put(
        "Bloc",
        DVec3::new(0.5, 0.75, 0.5),
        DVec3::new(0.75, 0.75, 0.75),
        [0.6, 0.35, 0.25],
    );
    put(
        "Pilier",
        DVec3::new(2.2, 1.5, -0.6),
        DVec3::new(0.25, 1.5, 0.25),
        [0.4, 0.5, 0.6],
    );
    put(
        "Pilier",
        DVec3::new(-1.6, 1.0, 1.4),
        DVec3::new(0.25, 1.0, 0.25),
        [0.5, 0.6, 0.4],
    );
    put(
        "Dalle",
        DVec3::new(-0.3, 3.0, -0.4),
        DVec3::new(1.4, 0.08, 1.0),
        [0.7, 0.7, 0.72],
    );
    // Further away: towers that only the far cascades reach.
    for (i, (x, z)) in [
        (-9.0, -14.0),
        (6.0, -22.0),
        (-16.0, -30.0),
        (14.0, -42.0),
        (-4.0, -55.0),
    ]
    .into_iter()
    .enumerate()
    {
        let height = 6.0 + 3.0 * (i % 3) as f64;
        put(
            "Tour",
            DVec3::new(x, height, z),
            DVec3::new(2.0, height, 2.0),
            [0.45, 0.47, 0.52],
        );
    }
    // `SPACE3D_DEMO_RAYS=1`: a row of louvres that let the sun through in stripes.
    if std::env::var_os("SPACE3D_DEMO_RAYS").is_some() {
        for i in 0..7 {
            put(
                "Persienne",
                DVec3::new(-0.5, 5.0, -4.5 + 1.5 * f64::from(i)),
                DVec3::new(4.0, 0.06, 0.4),
                [0.5, 0.5, 0.55],
            );
        }
    }
    if std::env::var_os("SPACE3D_DEMO_CLEAR").is_none() {
        let shadows = ShadowParams {
            enabled: true,
            distance: 80.0,
            ..ShadowParams::default()
        };
        history
            .execute(&mut scene, SetShadows::new(shadows))
            .unwrap();
    }
    // ... and a haze whose glow the shadows cut into light shafts.
    if std::env::var_os("SPACE3D_DEMO_RAYS").is_some() {
        let fog = space3d_core::FogParams {
            enabled: true,
            color: [0.2, 0.25, 0.35],
            visibility: 30.0,
            height: 60.0,
            glow: 1.0,
            rays: std::env::var("SPACE3D_DEMO_RAYS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1.0),
            ..space3d_core::FogParams::default()
        };
        history
            .execute(&mut scene, space3d_core::SetFog::new(fog))
            .unwrap();
    }
    std::fs::write(out, scene_to_json(&scene).unwrap()).unwrap();
}
