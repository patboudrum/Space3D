//! The post-processing (P6.3): one undoable command, saved in format v19, older files load
//! without it and inconsistent ones are refused.

use serde_json::{Value, json};
use space3d_core::{
    History, PROJECT_VERSION, PostParams, ProjectError, Scene, SceneError, SetPost,
    scene_from_json, scene_to_json,
};

fn custom() -> PostParams {
    PostParams {
        bloom: true,
        bloom_threshold: 0.6,
        bloom_intensity: 1.25,
        bloom_radius: 0.75,
        taa: true,
        taa_feedback: 0.8,
    }
}

#[test]
fn a_new_scene_has_no_post_processing() {
    let p = *Scene::new().post();
    assert_eq!(p, PostParams::default());
    assert!(!p.bloom && !p.taa);
}

#[test]
fn the_post_processing_is_one_undo_step_and_validated() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    history.execute(&mut scene, SetPost::new(custom())).unwrap();
    assert_eq!(*scene.post(), custom());
    history.undo(&mut scene).unwrap();
    assert_eq!(*scene.post(), PostParams::default());
    history.redo(&mut scene).unwrap();
    assert_eq!(*scene.post(), custom());

    // A refused value leaves no trace: same settings, same history.
    let depth = history.undo_len();
    for bad in [
        PostParams {
            bloom_threshold: 3.0,
            ..custom()
        },
        PostParams {
            bloom_radius: -1.0,
            ..custom()
        },
        PostParams {
            taa_feedback: 1.0,
            ..custom()
        },
        PostParams {
            bloom_intensity: f32::NAN,
            ..custom()
        },
    ] {
        assert!(matches!(
            history.execute(&mut scene, SetPost::new(bad)),
            Err(SceneError::InvalidPost(_))
        ));
    }
    assert_eq!(*scene.post(), custom());
    assert_eq!(history.undo_len(), depth);
}

#[test]
fn the_project_round_trips_the_post_processing_in_format_v19() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    history.execute(&mut scene, SetPost::new(custom())).unwrap();
    let text = scene_to_json(&scene).unwrap();
    let doc: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["version"], PROJECT_VERSION);
    assert_eq!(doc["scene"]["post"]["bloom"], true);
    assert_eq!(doc["scene"]["post"]["taa"], true);
    let back = scene_from_json(&text).unwrap();
    assert_eq!(*back.post(), custom());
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
fn a_version_18_file_loads_without_post_processing() {
    let scene = scene_from_json(&document(18, json!({}))).unwrap();
    assert_eq!(*scene.post(), PostParams::default());
}

#[test]
fn partial_post_processing_gets_defaults_and_a_bad_block_is_refused() {
    let partial = scene_from_json(&document(19, json!({ "post": { "taa": true } }))).unwrap();
    assert_eq!(
        *partial.post(),
        PostParams {
            taa: true,
            ..PostParams::default()
        }
    );
    for bad in [
        json!({ "bloom_threshold": 2.0 }),
        json!({ "bloom_radius": -1.0 }),
        json!({ "bloom_intensity": 50.0 }),
        json!({ "taa_feedback": 1.0 }),
    ] {
        assert!(
            matches!(
                scene_from_json(&document(19, json!({ "post": bad }))),
                Err(ProjectError::Invalid(_))
            ),
            "{bad}"
        );
    }
}

/// Writes a demo project to `$SPACE3D_DEMO_OUT`: a dark floor, a wall of glowing panels in three
/// colours and a few lamps on posts. Bloom and TAA are on unless `SPACE3D_DEMO_CLEAR` is set:
/// `SPACE3D_DEMO_OUT=/tmp/post.s3d cargo test -p space3d-core --test post -- --ignored`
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
    let mut put =
        |name: &str, centre: DVec3, scale: DVec3, base: [f32; 3], glow: Option<[f32; 3]>| {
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
            material.base_color = base;
            material.roughness = 0.6;
            if let Some(colour) = glow {
                material.emission = colour;
                material.emission_strength = 6.0;
            }
            let add = AddMaterial::new(id, material).assigned_to(MaterialTarget::object(node));
            history.execute(&mut scene, add).unwrap();
        };
    let dark = [0.05, 0.055, 0.07];
    put(
        "Sol",
        DVec3::new(0.0, -0.1, 0.0),
        DVec3::new(30.0, 0.1, 30.0),
        dark,
        None,
    );
    put(
        "Mur",
        DVec3::new(0.0, 1.6, -2.5),
        DVec3::new(6.0, 1.6, 0.15),
        dark,
        None,
    );
    let colours = [[1.0, 0.45, 0.1], [0.1, 0.8, 1.0], [1.0, 1.0, 0.9]];
    for (i, colour) in colours.iter().enumerate() {
        let x = -3.6 + 3.6 * i as f64;
        put(
            "Panneau",
            DVec3::new(x, 1.7, -2.3),
            DVec3::new(0.9, 0.12, 0.05),
            dark,
            Some(*colour),
        );
        put(
            "Panneau",
            DVec3::new(x, 1.2, -2.3),
            DVec3::new(0.12, 0.5, 0.05),
            dark,
            Some(*colour),
        );
    }
    for (i, colour) in colours.iter().enumerate() {
        let x = -2.0 + 2.0 * i as f64;
        put(
            "Poteau",
            DVec3::new(x, 0.6, 0.5),
            DVec3::new(0.06, 0.6, 0.06),
            dark,
            None,
        );
        put(
            "Lampe",
            DVec3::new(x, 1.3, 0.5),
            DVec3::splat(0.14),
            dark,
            Some(*colour),
        );
    }
    if std::env::var_os("SPACE3D_DEMO_CLEAR").is_none() {
        let post = PostParams {
            bloom: true,
            bloom_threshold: 0.7,
            bloom_intensity: 1.0,
            bloom_radius: 0.6,
            taa: true,
            ..PostParams::default()
        };
        history.execute(&mut scene, SetPost::new(post)).unwrap();
    }
    std::fs::write(out, scene_to_json(&scene).unwrap()).unwrap();
}
