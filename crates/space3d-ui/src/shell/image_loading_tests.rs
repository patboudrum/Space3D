//! Adding a picture to the image library from a file: read by a worker, added and assigned as one
//! undo step, refusals reported and nothing changed.

use std::path::{Path, PathBuf};
use std::time::Duration;

use space3d_core::{MaterialId, MaterialTarget, NodeKind, PrimitiveKind};

use super::boolean_tests::frame;
use super::*;

fn shell_with_material() -> (Shell, MaterialId) {
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    let mut shell = Shell::new(Layouts::default(), gpu);
    shell.apply(EditRequest::Add {
        kind: NodeKind::Mesh(PrimitiveKind::Cube),
        parent: None,
    });
    let node = shell.selection().unwrap();
    shell.apply(EditRequest::AddMaterial(vec![MaterialTarget::object(node)]));
    let id = shell.scene().materials().last().unwrap().0;
    (shell, id)
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("space3d-ui-img-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_png(path: &Path) {
    let data = vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 9, 9, 9, 255];
    let image = space3d_core::SceneImage::new("x", 2, 2, data).unwrap();
    std::fs::write(path, image.to_png().unwrap()).unwrap();
}

/// Draws frames until the worker has answered.
fn settle(shell: &mut Shell) {
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    for _ in 0..400 {
        frame(&ctx, shell, None);
        if !shell.loading_image() {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("the picture was never delivered");
}

fn ask_and_load(shell: &mut Shell, material: MaterialId, path: PathBuf) {
    shell.apply(EditRequest::PickImage(material));
    assert!(
        shell.image_for == Some(material),
        "the request is remembered"
    );
    shell.load_image(path);
    assert!(shell.loading_image());
}

#[test]
fn a_picture_file_becomes_the_base_map_in_one_undo_step() {
    let (mut shell, material) = shell_with_material();
    let dir = temp_dir("ok");
    let path = dir.join("plates.png");
    write_png(&path);
    let steps = shell.history.undo_len();

    ask_and_load(&mut shell, material, path);
    assert_eq!(
        shell.scene().image_count(),
        0,
        "nothing before the worker answers"
    );
    settle(&mut shell);

    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    let (id, image) = shell.scene().images().next().unwrap();
    assert_eq!(image.name, "plates.png");
    assert_eq!(shell.scene().material(material).unwrap().base_map, Some(id));
    assert_eq!(shell.images().len(), 1, "the viewport is given the library");
    assert_eq!(shell.history.undo_len(), steps + 1);
    assert!(shell.has_unsaved_changes());

    shell.undo();
    assert_eq!(shell.scene().image_count(), 0);
    assert_eq!(shell.scene().material(material).unwrap().base_map, None);
    shell.redo();
    assert_eq!(shell.scene().material(material).unwrap().base_map, Some(id));
}

#[test]
fn a_bad_file_is_reported_in_both_languages_and_nothing_changes() {
    let dir = temp_dir("bad");
    let text = dir.join("fake.png");
    std::fs::write(&text, b"not a picture").unwrap();
    for (language, expected) in [
        (space3d_i18n::Language::En, "Could not load the image"),
        (space3d_i18n::Language::Fr, "Impossible de charger l'image"),
    ] {
        space3d_i18n::set_language(language);
        let (mut shell, material) = shell_with_material();
        let steps = shell.history.undo_len();
        ask_and_load(&mut shell, material, text.clone());
        settle(&mut shell);
        let message = shell.edit_error.clone().expect("an error is shown");
        assert!(message.contains(expected), "{message}");
        assert_eq!(shell.scene().image_count(), 0);
        assert_eq!(shell.history.undo_len(), steps);

        let (mut shell, material) = shell_with_material();
        ask_and_load(&mut shell, material, dir.join("missing.png"));
        settle(&mut shell);
        assert!(shell.edit_error.is_some(), "a missing file is reported");
    }
}

#[test]
fn a_material_deleted_meanwhile_refuses_the_picture() {
    let (mut shell, material) = shell_with_material();
    let dir = temp_dir("gone");
    let path = dir.join("plates.png");
    write_png(&path);
    ask_and_load(&mut shell, material, path);
    shell.apply(EditRequest::RemoveMaterial(material));
    settle(&mut shell);
    assert!(shell.edit_error.is_some());
    assert_eq!(shell.scene().image_count(), 0, "no orphan picture");
}

#[test]
fn a_path_without_a_request_loads_nothing() {
    let (mut shell, _) = shell_with_material();
    shell.load_image(PathBuf::from("/nowhere.png"));
    assert!(!shell.loading_image());
}

#[test]
fn deleting_an_image_is_one_undo_step() {
    let (mut shell, material) = shell_with_material();
    let dir = temp_dir("delete");
    let path = dir.join("plates.png");
    write_png(&path);
    ask_and_load(&mut shell, material, path);
    settle(&mut shell);
    let id = shell.scene().images().next().unwrap().0;
    shell.apply(EditRequest::RemoveImage(id));
    assert_eq!(shell.scene().image_count(), 0);
    assert_eq!(shell.scene().material(material).unwrap().base_map, None);
    shell.undo();
    assert_eq!(shell.scene().material(material).unwrap().base_map, Some(id));
}
