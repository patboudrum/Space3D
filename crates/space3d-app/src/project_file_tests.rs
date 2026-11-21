//! The model import worker: a real file read on a real thread, answered to the shell.

use std::time::{Duration, Instant};

use space3d_io::export_model;
use space3d_ui::{GpuSummary, Layouts};

use super::*;

fn shell() -> Shell {
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    Shell::new(Layouts::default(), gpu)
}

/// Draws frames until the shell stops reading the model (or fails the test after 30 s).
fn wait_for_import(shell: &mut Shell) {
    let ctx = egui::Context::default();
    let deadline = Instant::now() + Duration::from_secs(30);
    while shell.importing_model() {
        assert!(Instant::now() < deadline, "the import never finished");
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| shell.show(ui));
        output.textures_delta.clear();
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("space3d-app-imp-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_model_is_read_on_a_worker_and_added_as_one_undo_step() {
    let dir = temp_dir("ok");
    let path = dir.join("part.glb");
    let mut shell = shell();
    export_model(&path, shell.scene()).unwrap();
    let objects = shell.scene().len();

    import_in_background(&mut shell, path, ModelConvention::SCENE);
    assert!(shell.importing_model(), "answered later, not on this call");
    assert_eq!(shell.scene().len(), objects);
    wait_for_import(&mut shell);
    assert!(shell.scene().len() > objects);
    assert!(shell.has_unsaved_changes());
    shell.undo();
    assert_eq!(shell.scene().len(), objects);
}

#[test]
fn a_file_the_worker_cannot_read_leaves_the_scene_alone() {
    let dir = temp_dir("bad");
    let path = dir.join("broken.glb");
    std::fs::write(&path, b"not a glb at all").unwrap();
    let mut shell = shell();
    let objects = shell.scene().len();

    import_in_background(&mut shell, path, ModelConvention::SCENE);
    wait_for_import(&mut shell);
    assert_eq!(shell.scene().len(), objects);
    assert!(!shell.has_unsaved_changes());
}
