//! The user's templates on disk: listing, the whole save → open cycle with a real worker, and
//! the guard on deleting.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use space3d_io::PROJECT_EXTENSION;
use space3d_ui::{GpuSummary, Layouts};

use super::*;
use crate::project_file::open_in_background_as;

fn shell() -> Shell {
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    Shell::new(Layouts::default(), gpu)
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("space3d-app-tpl-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn project(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.{PROJECT_EXTENSION}"))
}

/// Draws frames until the shell has read the project (or fails the test after 30 s).
fn wait_for_open(shell: &mut Shell) {
    let ctx = egui::Context::default();
    let deadline = Instant::now() + Duration::from_secs(30);
    while shell.opening_project() {
        assert!(Instant::now() < deadline, "the project never opened");
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| shell.show(ui));
        output.textures_delta.clear();
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_missing_folder_has_no_templates() {
    assert!(scan(&temp_dir("none").join("absent")).is_empty());
}

#[test]
fn the_templates_are_the_project_files_sorted_without_regard_to_case_with_their_thumbnail() {
    let dir = temp_dir("scan");
    for name in ["banana", "Cherry", "apple"] {
        std::fs::write(project(&dir, name), b"{}").unwrap();
    }
    std::fs::write(dir.join("apple.png"), b"png bytes").unwrap();
    // Not templates: a thumbnail alone, another file, a folder with a project's name.
    std::fs::write(dir.join("orphan.png"), b"x").unwrap();
    std::fs::write(dir.join("notes.txt"), b"x").unwrap();
    std::fs::create_dir(project(&dir, "folder")).unwrap();

    let found = scan(&dir);
    let names: Vec<_> = found.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["apple", "banana", "Cherry"]);
    assert_eq!(found[0].thumbnail.as_deref(), Some(&b"png bytes"[..]));
    assert_eq!(found[1].thumbnail, None);
}

/// A scene of `count` cubes.
fn cubes(count: usize) -> space3d_core::Scene {
    use space3d_core::{AddNode, History, NodeKind, PrimitiveKind, Scene};
    let (mut scene, mut history) = (Scene::new(), History::default());
    for index in 0..count {
        let id = scene.allocate_id();
        let add = AddNode::new(
            id,
            format!("Cube {index}"),
            NodeKind::Mesh(PrimitiveKind::Cube),
        );
        history.execute(&mut scene, add).unwrap();
    }
    scene
}

#[test]
fn a_saved_template_is_read_back_as_an_untitled_project() {
    let dir = temp_dir("cycle");
    let file = project(&dir.join("templates"), "Mine");
    let mut working = shell();
    working.project_loaded(cubes(3), dir.join("work.space3d"));

    save(&mut working, &file);
    assert!(file.is_file());
    let listed = scan(&dir.join("templates"));
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].name, "Mine");
    // Saving a template does not make it the project: the shell still has its own file.
    assert!(working.title().contains("work"));

    // A fresh session opens the template: its three cubes, untitled, nothing to save.
    let mut fresh = shell();
    let untitled = fresh.title();
    open_in_background_as(&mut fresh, file, true);
    wait_for_open(&mut fresh);
    assert_eq!(fresh.scene().len(), 3);
    assert!(!fresh.has_unsaved_changes());
    assert_eq!(fresh.title(), untitled);
}

#[test]
fn only_a_project_file_inside_the_folder_is_deleted_with_its_thumbnail() {
    let dir = temp_dir("delete");
    let other = temp_dir("delete-other");
    let (mine, thumb) = (project(&dir, "Mine"), dir.join("Mine.png"));
    std::fs::write(&mine, b"{}").unwrap();
    std::fs::write(&thumb, b"png").unwrap();
    let outside = project(&other, "Outside");
    std::fs::write(&outside, b"{}").unwrap();
    let text = dir.join("notes.txt");
    std::fs::write(&text, b"x").unwrap();

    assert!(!delete_files(&dir, &outside), "a project elsewhere");
    assert!(!delete_files(&dir, &text), "not a project");
    assert!(!delete_files(&dir, &dir.join("..").join("x.space3d")));
    assert!(outside.exists() && text.exists() && mine.exists());

    assert!(delete_files(&dir, &mine));
    assert!(!mine.exists() && !thumb.exists());
    // A template with no thumbnail, or already gone, is fine too.
    assert!(!delete_files(&dir, &mine));
}
