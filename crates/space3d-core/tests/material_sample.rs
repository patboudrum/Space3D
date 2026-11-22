//! The material sample scene (E9.2d): a sphere wearing a preset, lit the same way every time.

use space3d_core::{
    History, NodeKind, PRESETS, PrimitiveKind, Scene, SceneError, material_sample, scene_to_json,
};

/// The sample of `id` built on a fresh scene, as JSON.
fn built(id: &str) -> String {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let sample = material_sample(&mut scene, id, &[]).unwrap();
    history.execute(&mut scene, sample.command).unwrap();
    scene_to_json(&scene).unwrap()
}

#[test]
fn a_sample_is_one_undo_step_with_a_sphere_wearing_the_preset() {
    for preset in PRESETS {
        let (mut scene, mut history) = (Scene::new(), History::default());
        let sample = material_sample(&mut scene, preset.id, &[]).unwrap();
        history.execute(&mut scene, sample.command).unwrap();
        let node = scene.node(sample.sphere).unwrap();
        assert_eq!(node.kind, NodeKind::Mesh(PrimitiveKind::Sphere));
        assert_eq!(scene.material_count(), 1, "{}", preset.id);
        // The sphere plus its three lights.
        assert_eq!(scene.len(), 4, "{}", preset.id);
        history.undo(&mut scene).unwrap();
        assert_eq!(scene.len(), 0, "{}", preset.id);
        assert_eq!(scene.material_count(), 0, "{}", preset.id);
    }
}

#[test]
fn the_sample_replaces_the_nodes_it_is_given() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let cube = scene.allocate_id();
    history
        .execute(
            &mut scene,
            space3d_core::AddNode::new(cube, "Cube", NodeKind::Mesh(PrimitiveKind::Cube)),
        )
        .unwrap();
    let sample = material_sample(&mut scene, "gold", &[cube]).unwrap();
    history.execute(&mut scene, sample.command).unwrap();
    assert!(scene.node(cube).is_none());
    assert!(scene.node(sample.sphere).is_some());
}

#[test]
fn the_same_preset_gives_the_same_scene_and_another_preset_another_one() {
    assert_eq!(built("chrome"), built("chrome"));
    assert_ne!(built("chrome"), built("gold"));
}

#[test]
fn an_unknown_preset_is_refused_and_changes_nothing() {
    let mut scene = Scene::new();
    let before = scene_to_json(&scene).unwrap();
    assert!(matches!(
        material_sample(&mut scene, "no-such-preset", &[]),
        Err(SceneError::InvalidMaterial(_))
    ));
    assert_eq!(scene_to_json(&scene).unwrap(), before);
}
