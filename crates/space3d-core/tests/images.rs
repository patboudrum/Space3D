//! The image library (project format v31): commands, undo, base map of a material, project files.

use serde_json::Value;
use space3d_core::{
    AddImage, AddMaterial, History, ImageId, MAX_IMAGES, Material, MaterialId, PROJECT_VERSION,
    ProjectError, RemoveImage, Scene, SceneError, SceneImage, SetMaterial, scene_from_json,
    scene_to_json,
};

fn picture(seed: u8) -> SceneImage {
    let rgba = (0..4 * 3 * 2)
        .map(|i| (i as u8).wrapping_mul(seed))
        .collect();
    SceneImage::new(format!("picture {seed}"), 3, 2, rgba).unwrap()
}

fn add_image(scene: &mut Scene, history: &mut History, seed: u8) -> ImageId {
    let id = scene.allocate_image_id();
    history
        .execute(scene, AddImage::new(id, picture(seed)))
        .unwrap();
    id
}

fn add_material(scene: &mut Scene, history: &mut History, map: Option<ImageId>) -> MaterialId {
    let id = scene.allocate_material_id();
    let mut material = Material::new("painted");
    material.base_map = map;
    history
        .execute(scene, AddMaterial::new(id, material))
        .unwrap();
    id
}

#[test]
fn adding_an_image_is_one_undo_step() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let id = add_image(&mut scene, &mut history, 3);
    assert_eq!(scene.image(id), Some(&picture(3)));
    history.undo(&mut scene).unwrap();
    assert_eq!(scene.image_count(), 0);
    history.redo(&mut scene).unwrap();
    assert_eq!(scene.image(id), Some(&picture(3)));
    // Ids are never reused, even after an undone add.
    history.undo(&mut scene).unwrap();
    assert_ne!(scene.allocate_image_id(), id);
}

#[test]
fn the_library_is_bounded_and_ids_are_unique() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    for seed in 0..MAX_IMAGES {
        add_image(&mut scene, &mut history, seed as u8 + 1);
    }
    let id = scene.allocate_image_id();
    assert!(matches!(
        history.execute(&mut scene, AddImage::new(id, picture(1))),
        Err(SceneError::InvalidMaterial(_))
    ));
    let mut other = Scene::new();
    let mut h = History::default();
    let taken = add_image(&mut other, &mut h, 1);
    assert!(
        h.execute(&mut other, AddImage::new(taken, picture(2)))
            .is_err()
    );
}

#[test]
fn a_material_can_only_use_an_image_of_the_library() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let ghost = scene.allocate_image_id();
    let id = scene.allocate_material_id();
    let mut material = Material::new("m");
    material.base_map = Some(ghost);
    assert_eq!(
        history.execute(&mut scene, AddMaterial::new(id, material)),
        Err(SceneError::ImageNotFound(ghost.raw()))
    );
    assert_eq!(scene.material_count(), 0);

    let plain = add_material(&mut scene, &mut history, None);
    let mut edited = scene.material(plain).unwrap().clone();
    edited.base_map = Some(ghost);
    assert_eq!(
        history.execute(&mut scene, SetMaterial::new(plain, edited)),
        Err(SceneError::ImageNotFound(ghost.raw()))
    );
    assert_eq!(scene.material(plain).unwrap().base_map, None);
}

#[test]
fn removing_an_image_clears_its_materials_and_undo_restores_them() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let image = add_image(&mut scene, &mut history, 5);
    let other = add_image(&mut scene, &mut history, 6);
    let a = add_material(&mut scene, &mut history, Some(image));
    let b = add_material(&mut scene, &mut history, Some(other));
    let c = add_material(&mut scene, &mut history, Some(image));
    assert_eq!(scene.image_uses(image), vec![a, c]);

    history
        .execute(&mut scene, RemoveImage::new(image))
        .unwrap();
    assert_eq!(scene.image(image), None);
    assert_eq!(scene.material(a).unwrap().base_map, None);
    assert_eq!(scene.material(c).unwrap().base_map, None);
    assert_eq!(scene.material(b).unwrap().base_map, Some(other));

    history.undo(&mut scene).unwrap();
    assert_eq!(scene.image(image), Some(&picture(5)));
    assert_eq!(scene.material(a).unwrap().base_map, Some(image));
    assert_eq!(scene.material(c).unwrap().base_map, Some(image));
    let ghost = scene.allocate_image_id();
    assert_eq!(
        history.execute(&mut scene, RemoveImage::new(ghost)),
        Err(SceneError::ImageNotFound(ghost.raw()))
    );
}

#[test]
fn images_and_base_maps_survive_a_project_round_trip() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let first = add_image(&mut scene, &mut history, 9);
    let second = add_image(&mut scene, &mut history, 11);
    let material = add_material(&mut scene, &mut history, Some(second));
    let text = scene_to_json(&scene).unwrap();
    let back = scene_from_json(&text).unwrap();
    assert_eq!(back.image(first), Some(&picture(9)));
    assert_eq!(back.image(second), Some(&picture(11)));
    assert_eq!(back.material(material).unwrap().base_map, Some(second));
    assert_eq!(scene_to_json(&back).unwrap(), text);
}

#[test]
fn an_id_given_up_is_not_given_again_after_a_save() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    add_image(&mut scene, &mut history, 1);
    let last = add_image(&mut scene, &mut history, 2);
    history.execute(&mut scene, RemoveImage::new(last)).unwrap();
    let mut back = scene_from_json(&scene_to_json(&scene).unwrap()).unwrap();
    assert!(back.allocate_image_id().raw() > last.raw());
}

#[test]
fn adding_an_image_for_a_material_replaces_its_map_and_undo_puts_the_old_one_back() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let old = add_image(&mut scene, &mut history, 1);
    let material = add_material(&mut scene, &mut history, Some(old));
    let id = scene.allocate_image_id();
    let command = AddImage::new(id, picture(2)).used_by(material);
    history.execute(&mut scene, command).unwrap();
    assert_eq!(scene.material(material).unwrap().base_map, Some(id));
    history.undo(&mut scene).unwrap();
    assert_eq!(scene.material(material).unwrap().base_map, Some(old));
    assert_eq!(scene.image_count(), 1);
    history.redo(&mut scene).unwrap();
    assert_eq!(scene.material(material).unwrap().base_map, Some(id));

    // A material that does not exist refuses the whole step: no orphan image.
    let ghost = scene.allocate_material_id();
    let next = scene.allocate_image_id();
    let command = AddImage::new(next, picture(3)).used_by(ghost);
    assert_eq!(
        history.execute(&mut scene, command),
        Err(SceneError::MaterialNotFound(ghost.raw()))
    );
    assert_eq!(scene.image(next), None);
}

#[test]
fn a_scene_without_images_writes_none_and_an_older_file_reads() {
    let scene = Scene::new();
    let text = scene_to_json(&scene).unwrap();
    assert!(!text.contains("\"images\""));
    let mut doc: Value = serde_json::from_str(&text).unwrap();
    doc["version"] = Value::from(30);
    let read = scene_from_json(&doc.to_string()).unwrap();
    assert_eq!(read.image_count(), 0);
    const { assert!(PROJECT_VERSION >= 31) };
}

#[test]
fn malformed_libraries_are_refused() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let image = add_image(&mut scene, &mut history, 2);
    add_material(&mut scene, &mut history, Some(image));
    let text = scene_to_json(&scene).unwrap();
    let edit = |change: &dyn Fn(&mut Value)| {
        let mut doc: Value = serde_json::from_str(&text).unwrap();
        change(&mut doc["scene"]);
        scene_from_json(&doc.to_string())
    };
    let invalid = |r: Result<Scene, ProjectError>| matches!(r, Err(ProjectError::Invalid(_)));
    assert!(invalid(edit(&|s| s["images"][0]["png"] = "@@@".into())));
    assert!(invalid(edit(&|s| s["images"][0]["png"] = "AAAA".into())));
    assert!(invalid(
        edit(&|s| s["materials"][0]["base_map"] = 42.into())
    ));
    assert!(invalid(edit(&|s| {
        let copy = s["images"][0].clone();
        s["images"].as_array_mut().unwrap().push(copy);
    })));
    assert!(invalid(edit(&|s| {
        let copy = s["images"][0].clone();
        for _ in 0..MAX_IMAGES {
            s["images"].as_array_mut().unwrap().push(copy.clone());
        }
    })));
}
