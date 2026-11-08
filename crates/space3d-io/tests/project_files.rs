//! Project files through the real file system.

use std::path::{Path, PathBuf};

use space3d_core::{AddNode, History, NodeKind, PrimitiveKind, ProjectError, Scene};
use space3d_io::{ProjectIoError, load_project, save_project};

/// A fresh empty directory under the system temp dir, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("space3d-io-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self, file: &str) -> PathBuf {
        self.0.join(file)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scene() -> Scene {
    let mut scene = Scene::new();
    let mut history = History::default();
    let mut parent = None;
    for name in ["hull", "wing", "engine"] {
        let id = scene.allocate_id();
        history
            .execute(
                &mut scene,
                AddNode::new(id, name, NodeKind::Mesh(PrimitiveKind::Cube)).under(parent),
            )
            .unwrap();
        parent = Some(id);
    }
    scene
}

fn entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn save_then_load_round_trips() {
    let dir = TempDir::new("roundtrip");
    let path = dir.path("ship.space3d");
    let original = scene();
    save_project(&path, &original).unwrap();
    assert_eq!(load_project(&path).unwrap(), original);
    assert_eq!(entries(&dir.0), ["ship.space3d"], "no temporary file left");
}

#[test]
fn save_creates_missing_directories_and_overwrites() {
    let dir = TempDir::new("nested");
    let path = dir.path("a/b/ship.space3d");
    save_project(&path, &scene()).unwrap();
    save_project(&path, &Scene::new()).unwrap();
    assert!(load_project(&path).unwrap().is_empty());
}

#[test]
fn missing_file_is_an_io_error() {
    let dir = TempDir::new("missing");
    let err = load_project(&dir.path("nope.space3d")).unwrap_err();
    assert!(matches!(err, ProjectIoError::Io { .. }), "{err}");
}

#[test]
fn garbage_and_foreign_files_are_rejected() {
    let dir = TempDir::new("garbage");
    let path = dir.path("x.space3d");
    for (content, expected) in [
        ("hello", "Malformed"),
        ("{\"format\":\"other\",\"version\":1}", "NotAProject"),
        (
            "{\"format\":\"space3d-project\",\"version\":99,\"scene\":{}}",
            "TooNew",
        ),
    ] {
        std::fs::write(&path, content).unwrap();
        let err = load_project(&path).unwrap_err();
        let ProjectIoError::Project { source, .. } = &err else {
            panic!("expected a project error, got {err}");
        };
        let name = format!("{source:?}");
        assert!(name.starts_with(expected), "{name}");
    }
    std::fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
    assert!(load_project(&path).is_err(), "binary data");
}

#[test]
fn failed_save_keeps_the_existing_file() {
    let dir = TempDir::new("failed");
    let path = dir.path("ship.space3d");
    let original = scene();
    save_project(&path, &original).unwrap();
    // A directory squatting on the temp name makes the write fail.
    std::fs::create_dir(dir.path("ship.space3d.tmp")).unwrap();
    assert!(save_project(&path, &Scene::new()).is_err());
    assert_eq!(load_project(&path).unwrap(), original, "old file intact");
}

#[test]
fn unsaveable_scene_does_not_touch_the_disk() {
    use space3d_core::{SetTransform, Transform};
    let dir = TempDir::new("nan");
    let mut scene = scene();
    let id = scene.children(None)[0];
    let bad = Transform::from_translation(glam_nan());
    History::default()
        .execute(&mut scene, SetTransform::new(id, bad))
        .unwrap();
    let path = dir.path("ship.space3d");
    let err = save_project(&path, &scene).unwrap_err();
    assert!(matches!(
        err,
        ProjectIoError::Project {
            source: ProjectError::NonFinite(_),
            ..
        }
    ));
    assert!(entries(&dir.0).is_empty());
}

fn glam_nan() -> glam::DVec3 {
    glam::DVec3::new(f64::NAN, 0.0, 0.0)
}
