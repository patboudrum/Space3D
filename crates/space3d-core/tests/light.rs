//! Lights and the camera lens (P5.4): a light is a group node, edited by one undoable command;
//! the lens belongs to the scene; both are saved in format v15 and refused when inconsistent.

use glam::{DQuat, DVec3};
use serde_json::{Value, json};
use space3d_core::{
    AddNode, History, LensParams, LightKind, LightParams, NodeId, NodeKind, PROJECT_VERSION,
    PrimitiveKind, ProjectError, Scene, SceneError, SetLens, SetLight, Transform, scene_from_json,
    scene_to_json,
};

fn custom() -> LightParams {
    LightParams {
        kind: LightKind::Area,
        color: [0.2, 0.4, 0.9],
        intensity: 123.5,
        size: 4.25,
        height: 1.5,
    }
}

fn with_light(light: LightParams) -> (Scene, History, NodeId) {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let id = scene.allocate_id();
    let add = AddNode::new(id, "Lamp", NodeKind::Group)
        .with_light(light)
        .with_transform(Transform {
            translation: DVec3::new(1.0, 5.0, 2.0),
            rotation: DQuat::from_rotation_x(-1.0),
            ..Transform::IDENTITY
        });
    history.execute(&mut scene, add).unwrap();
    (scene, history, id)
}

fn light(scene: &Scene, id: NodeId) -> Option<LightParams> {
    scene.node(id).unwrap().light
}

#[test]
fn a_light_is_a_group_that_keeps_its_parameters() {
    let (scene, _, id) = with_light(custom());
    assert_eq!(light(&scene, id), Some(custom()));
    assert_eq!(scene.node(id).unwrap().kind, NodeKind::Group);
    assert_eq!(scene.lights(), vec![(id, custom())]);
}

#[test]
fn adding_and_editing_a_light_are_undoable() {
    let (mut scene, mut history, id) = with_light(custom());
    let sun = LightParams::new(LightKind::Sun);
    history.execute(&mut scene, SetLight::new(id, sun)).unwrap();
    assert_eq!(light(&scene, id), Some(sun));
    history.undo(&mut scene).unwrap();
    assert_eq!(light(&scene, id), Some(custom()));
    history.redo(&mut scene).unwrap();
    assert_eq!(light(&scene, id), Some(sun));
    history.undo(&mut scene).unwrap();
    history.undo(&mut scene).unwrap();
    assert!(scene.node(id).is_none(), "undoing the add removes the node");
    assert!(scene.lights().is_empty());
}

#[test]
fn bad_light_edits_are_refused_without_a_trace() {
    let (mut scene, mut history, id) = with_light(custom());
    let before = scene.clone();
    let depth = history.undo_len();
    let bad = LightParams {
        intensity: f32::NAN,
        ..custom()
    };
    assert!(matches!(
        history.execute(&mut scene, SetLight::new(id, bad)),
        Err(SceneError::InvalidLight(_))
    ));
    let cube = scene.allocate_id();
    history
        .execute(
            &mut scene,
            AddNode::new(cube, "Box", NodeKind::Mesh(PrimitiveKind::Cube)),
        )
        .unwrap();
    assert!(matches!(
        history.execute(&mut scene, SetLight::new(cube, custom())),
        Err(SceneError::NotALight(_))
    ));
    assert!(scene.node(cube).unwrap().light.is_none());
    let missing = scene.allocate_id();
    assert!(matches!(
        history.execute(&mut scene, SetLight::new(missing, custom())),
        Err(SceneError::NotFound(_))
    ));
    assert_eq!(history.undo_len(), depth + 1, "only the box was recorded");
    history.undo(&mut scene).unwrap();
    // Allocated ids are never reused, so only the nodes must be back as they were.
    assert_eq!(scene.walk(), before.walk());
    assert_eq!(light(&scene, id), light(&before, id));
}

#[test]
fn only_a_group_can_be_a_light() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let id = scene.allocate_id();
    let add = AddNode::new(id, "Box", NodeKind::Mesh(PrimitiveKind::Cube))
        .with_light(LightParams::new(LightKind::Point));
    assert!(matches!(
        history.execute(&mut scene, add),
        Err(SceneError::InvalidLight(_))
    ));
    assert!(scene.is_empty());
}

#[test]
fn the_lens_is_one_undo_step_and_validated() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    assert_eq!(*scene.lens(), LensParams::default());
    let lens = LensParams {
        focal_mm: 85.0,
        f_stop: 1.8,
        focus_distance: 12.5,
        auto_focus: false,
        dof: true,
    };
    history.execute(&mut scene, SetLens::new(lens)).unwrap();
    assert_eq!(*scene.lens(), lens);
    history.undo(&mut scene).unwrap();
    assert_eq!(*scene.lens(), LensParams::default());
    history.redo(&mut scene).unwrap();
    assert_eq!(*scene.lens(), lens);

    let depth = history.undo_len();
    let bad = LensParams {
        focal_mm: 1.0,
        ..lens
    };
    assert!(matches!(
        history.execute(&mut scene, SetLens::new(bad)),
        Err(SceneError::InvalidLens(_))
    ));
    assert_eq!(*scene.lens(), lens);
    assert_eq!(history.undo_len(), depth);
}

#[test]
fn the_project_round_trips_lights_and_lens_in_format_v15() {
    for kind in LightKind::ALL {
        let params = LightParams {
            intensity: 7.25,
            ..LightParams::new(kind)
        };
        let (mut scene, mut history, id) = with_light(params);
        let lens = LensParams {
            focal_mm: 200.0,
            f_stop: 2.0,
            focus_distance: 33.0,
            auto_focus: false,
            dof: true,
        };
        history.execute(&mut scene, SetLens::new(lens)).unwrap();
        let text = scene_to_json(&scene).unwrap();
        let doc: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(doc["version"], PROJECT_VERSION);
        assert_eq!(doc["scene"]["nodes"][0]["light"]["kind"], kind.id());
        let back = scene_from_json(&text).unwrap();
        assert_eq!(light(&back, id), Some(params), "{kind:?}");
        assert_eq!(*back.lens(), lens);
        assert_eq!(scene_to_json(&back).unwrap(), text, "stable");
    }
}

fn document(version: u32, light: Value, kind: &str, extra: Value) -> String {
    let mut node = json!({
        "id": 0, "parent": null, "name": "L", "kind": kind,
        "translation": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0, 1.0],
        "scale": [1.0, 1.0, 1.0], "light": light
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
fn a_partial_light_gets_its_kind_defaults_and_a_bad_one_is_refused() {
    let partial = scene_from_json(&document(
        15,
        json!({ "kind": "point" }),
        "group",
        json!({}),
    ))
    .unwrap();
    let id = partial.children(None)[0];
    assert_eq!(
        light(&partial, id),
        Some(LightParams::new(LightKind::Point))
    );

    let invalid = |light: Value, kind: &str| {
        matches!(
            scene_from_json(&document(15, light, kind, json!({}))),
            Err(ProjectError::Invalid(_))
        )
    };
    assert!(invalid(json!({ "kind": "laser" }), "group"), "unknown kind");
    assert!(
        invalid(json!({ "kind": "sun", "intensity": 99.0 }), "group"),
        "out of range"
    );
    assert!(invalid(json!({ "kind": "sun" }), "cube"), "not a group");
}

#[test]
fn a_bad_lens_is_refused_and_a_version_14_project_loads_with_the_defaults() {
    let mut doc: Value =
        serde_json::from_str(&document(15, json!({ "kind": "sun" }), "group", json!({}))).unwrap();
    doc["scene"]["lens"] = json!({ "focal_mm": 5000.0 });
    assert!(matches!(
        scene_from_json(&doc.to_string()),
        Err(ProjectError::Invalid(_))
    ));

    let old = json!({
        "format": "space3d-project", "version": 14,
        "scene": { "next_id": 0, "nodes": [] }
    });
    let scene = scene_from_json(&old.to_string()).unwrap();
    assert_eq!(*scene.lens(), LensParams::default());
    assert!(scene.lights().is_empty());
}

/// Writes a demo project to `$SPACE3D_DEMO_OUT`: glossy spheres in a row receding from the
/// default camera (the middle one at its orbit distance), a sun, a point light, an area light and
/// a 50 mm f/1.2 lens with depth of field:
/// `SPACE3D_DEMO_OUT=/tmp/lumieres.s3d cargo test -p space3d-core --test light -- --ignored`.
#[test]
#[ignore = "writes a file"]
fn write_the_demo_project() {
    use space3d_core::{AddMaterial, Material, MaterialTarget, PrimitiveKind};
    let Some(out) = std::env::var_os("SPACE3D_DEMO_OUT") else {
        return;
    };
    let (mut scene, mut history) = (Scene::new(), History::default());
    // The default camera: target (0, 1, 0), 7 units away, yaw 0.6, pitch 0.45.
    let (sy, cy, sp, cp) = (0.6f64.sin(), 0.6f64.cos(), 0.45f64.sin(), 0.45f64.cos());
    let eye = DVec3::new(0.0, 1.0, 0.0) + DVec3::new(cp * sy, sp, cp * cy) * 7.0;
    let forward = (DVec3::new(0.0, 1.0, 0.0) - eye).normalize();
    let right = forward.cross(DVec3::Y).normalize();
    let spheres = [
        (2.5, -0.1),
        (4.0, 0.15),
        (7.0, 0.0),
        (11.0, -0.12),
        (17.0, 0.1),
    ];
    for (i, (distance, side)) in spheres.into_iter().enumerate() {
        let centre = eye + forward * distance + right * (side * distance);
        let node = scene.allocate_id();
        let size = 0.3 + 0.03 * distance;
        let add = AddNode::new(node, "Bille", NodeKind::Mesh(PrimitiveKind::Sphere))
            .with_transform(Transform {
                translation: DVec3::new(centre.x, size, centre.z),
                scale: DVec3::splat(size),
                ..Transform::IDENTITY
            });
        history.execute(&mut scene, add).unwrap();
        let id = scene.allocate_material_id();
        let mut material = Material::new("Bille");
        material.base_color = [0.7, 0.72, 0.78];
        material.metallic = 0.9;
        material.roughness = 0.25 + 0.1 * i as f32;
        let add = AddMaterial::new(id, material).assigned_to(MaterialTarget::object(node));
        history.execute(&mut scene, add).unwrap();
    }
    let rotated = |yaw: f64, pitch: f64| DQuat::from_euler(glam::EulerRot::YXZ, yaw, pitch, 0.0);
    let lamps = [
        (
            LightKind::Sun,
            "Soleil",
            DVec3::new(-6.0, 8.0, 4.0),
            rotated(-0.6, -0.8),
            LightParams {
                intensity: 1.2,
                ..LightParams::new(LightKind::Sun)
            },
        ),
        (
            LightKind::Point,
            "Ponctuelle",
            DVec3::new(2.5, 1.2, 2.5),
            DQuat::IDENTITY,
            LightParams {
                color: [1.0, 0.45, 0.15],
                intensity: 25.0,
                size: 0.3,
                ..LightParams::new(LightKind::Point)
            },
        ),
        (
            LightKind::Area,
            "Zone",
            DVec3::new(-3.0, 2.5, -1.0),
            rotated(1.2, -0.4),
            LightParams {
                intensity: 45.0,
                ..LightParams::new(LightKind::Area)
            },
        ),
    ];
    for (_, name, position, rotation, light) in lamps {
        let id = scene.allocate_id();
        let add = AddNode::new(id, name, NodeKind::Group)
            .with_light(light)
            .with_transform(Transform {
                translation: position,
                rotation,
                ..Transform::IDENTITY
            });
        history.execute(&mut scene, add).unwrap();
    }
    // `SPACE3D_DEMO_WIDE=1`: a wide lens without depth of field, to see the lights' markers.
    let wide = std::env::var_os("SPACE3D_DEMO_WIDE").is_some();
    let lens = LensParams {
        focal_mm: if wide { 14.0 } else { 50.0 },
        f_stop: 1.2,
        dof: !wide,
        ..LensParams::default()
    };
    history.execute(&mut scene, SetLens::new(lens)).unwrap();
    std::fs::write(out, scene_to_json(&scene).unwrap()).unwrap();
}
