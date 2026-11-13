//! The ambient occlusion (P6.2): one undoable command, saved in format v18, older files load
//! without it and inconsistent ones are refused.

use serde_json::{Value, json};
use space3d_core::{
    AoParams, History, PROJECT_VERSION, ProjectError, Scene, SceneError, SetAo, scene_from_json,
    scene_to_json,
};

fn custom() -> AoParams {
    AoParams {
        enabled: true,
        radius: 3.5,
        intensity: 1.75,
        quality: 3,
    }
}

#[test]
fn a_new_scene_has_no_occlusion() {
    let a = *Scene::new().ao();
    assert_eq!(a, AoParams::default());
    assert!(!a.enabled);
}

#[test]
fn the_occlusion_is_one_undo_step_and_validated() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    history.execute(&mut scene, SetAo::new(custom())).unwrap();
    assert_eq!(*scene.ao(), custom());
    history.undo(&mut scene).unwrap();
    assert_eq!(*scene.ao(), AoParams::default());
    history.redo(&mut scene).unwrap();
    assert_eq!(*scene.ao(), custom());

    // A refused value leaves no trace: same occlusion, same history.
    let depth = history.undo_len();
    for bad in [
        AoParams {
            quality: 9,
            ..custom()
        },
        AoParams {
            radius: -2.0,
            ..custom()
        },
        AoParams {
            intensity: f32::NAN,
            ..custom()
        },
    ] {
        assert!(matches!(
            history.execute(&mut scene, SetAo::new(bad)),
            Err(SceneError::InvalidAo(_))
        ));
    }
    assert_eq!(*scene.ao(), custom());
    assert_eq!(history.undo_len(), depth);
}

#[test]
fn the_project_round_trips_the_occlusion_in_format_v18() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    history.execute(&mut scene, SetAo::new(custom())).unwrap();
    let text = scene_to_json(&scene).unwrap();
    let doc: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["version"], PROJECT_VERSION);
    assert_eq!(doc["scene"]["ao"]["enabled"], true);
    let back = scene_from_json(&text).unwrap();
    assert_eq!(*back.ao(), custom());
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
fn a_version_17_file_loads_without_occlusion() {
    let scene = scene_from_json(&document(17, json!({}))).unwrap();
    assert_eq!(*scene.ao(), AoParams::default());
}

#[test]
fn partial_occlusion_gets_defaults_and_a_bad_block_is_refused() {
    let partial = scene_from_json(&document(18, json!({ "ao": { "enabled": true } }))).unwrap();
    assert_eq!(
        *partial.ao(),
        AoParams {
            enabled: true,
            ..AoParams::default()
        }
    );
    for bad in [
        json!({ "quality": 0 }),
        json!({ "radius": -1.0 }),
        json!({ "intensity": 50.0 }),
    ] {
        assert!(
            matches!(
                scene_from_json(&document(18, json!({ "ao": bad }))),
                Err(ProjectError::Invalid(_))
            ),
            "{bad}"
        );
    }
}

/// Writes a demo project to `$SPACE3D_DEMO_OUT`: blocks and pillars standing on a ground slab,
/// a floating slab and a stack of steps, so there are creases and contacts everywhere. The
/// occlusion is on unless `SPACE3D_DEMO_CLEAR` is set:
/// `SPACE3D_DEMO_OUT=/tmp/ao.s3d cargo test -p space3d-core --test ao -- --ignored`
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
        material.roughness = 0.7;
        let add = AddMaterial::new(id, material).assigned_to(MaterialTarget::object(node));
        history.execute(&mut scene, add).unwrap();
    };
    let grey = [0.6, 0.6, 0.62];
    put(
        "Sol",
        DVec3::new(0.0, -0.5, 0.0),
        DVec3::new(2000.0, 0.5, 2000.0),
        [0.45, 0.43, 0.4],
    );
    put("Bloc", DVec3::new(0.5, 0.75, 0.5), DVec3::splat(0.75), grey);
    put(
        "Pilier",
        DVec3::new(2.4, 1.5, -0.6),
        DVec3::new(0.25, 1.5, 0.25),
        grey,
    );
    put(
        "Pilier",
        DVec3::new(-1.8, 1.0, 1.4),
        DVec3::new(0.25, 1.0, 0.25),
        grey,
    );
    // Steps leaning on the block, and a slab resting on two pillars.
    for i in 0..4 {
        let h = 0.2 * f64::from(i + 1);
        put(
            "Marche",
            DVec3::new(-1.6 + 0.4 * f64::from(i), h * 0.5, -1.4),
            DVec3::new(0.2, h * 0.5, 0.6),
            grey,
        );
    }
    put(
        "Dalle",
        DVec3::new(0.3, 3.05, 0.5),
        DVec3::new(2.6, 0.05, 1.2),
        grey,
    );
    if std::env::var_os("SPACE3D_DEMO_CLEAR").is_none() {
        let ao = AoParams {
            enabled: true,
            intensity: 1.5,
            ..AoParams::default()
        };
        history.execute(&mut scene, SetAo::new(ao)).unwrap();
    }
    std::fs::write(out, scene_to_json(&scene).unwrap()).unwrap();
}
