//! Performs the project file operations requested by the shell, with `space3d-io`.

use std::path::PathBuf;

use space3d_io::{load_project, save_project};
use space3d_ui::{FileOp, FileRequest, Shell};

/// Environment variable naming a project to open at startup (dev tool, screenshots).
const OPEN_ENV: &str = "SPACE3D_OPEN_PROJECT";

/// Runs the pending file request, if any. Returns `true` if something was done.
pub fn handle_requests(shell: &mut Shell) -> bool {
    let Some(request) = shell.take_file_request() else {
        return false;
    };
    match request {
        FileRequest::Open(path) => open(shell, path),
        FileRequest::Save(path) => save(shell, path),
    }
    true
}

/// Opens the project named by `SPACE3D_OPEN_PROJECT`, if set.
pub fn open_from_env(shell: &mut Shell) {
    if let Some(path) = std::env::var_os(OPEN_ENV).filter(|p| !p.is_empty()) {
        open(shell, PathBuf::from(path));
    }
}

fn open(shell: &mut Shell, path: PathBuf) {
    match load_project(&path) {
        Ok(scene) => {
            tracing::info!("project opened: {} ({} nodes)", path.display(), scene.len());
            shell.project_loaded(scene, path);
        }
        Err(err) => shell.file_failed(FileOp::Open, &err),
    }
}

fn save(shell: &mut Shell, path: PathBuf) {
    match save_project(&path, shell.scene()) {
        Ok(()) => {
            tracing::info!("project saved: {}", path.display());
            shell.project_saved(path);
        }
        Err(err) => shell.file_failed(FileOp::Save, &err),
    }
}
