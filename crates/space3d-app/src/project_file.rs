//! Performs the project file operations requested by the shell, with `space3d-io`.

use std::path::{Path, PathBuf};

use space3d_core::NodeId;
use space3d_io::{
    ExportCamera, ModelConvention, export_model_with_camera, export_selection_with_camera,
    import_model_with, load_project, load_project_deferred, save_project,
};
use space3d_platform::dialog::{self, PickSpec};
use space3d_ui::{FileFailure, FileOp, FileRequest, Shell};
use winit::window::Window;

use crate::user_templates;

/// Environment variable naming a project to open at startup (dev tool, screenshots).
const OPEN_ENV: &str = "SPACE3D_OPEN_PROJECT";

/// Environment variable naming a model (glTF / OBJ) to import at startup (dev tool, screenshots).
const IMPORT_ENV: &str = "SPACE3D_IMPORT_MODEL";

/// Runs the pending file request, if any. Returns `true` if something was done.
pub fn handle_requests(shell: &mut Shell, window: &Window) -> bool {
    let Some(request) = shell.take_file_request() else {
        return false;
    };
    match request {
        FileRequest::Open(path) => open_in_background_as(shell, path, false),
        FileRequest::Save(path) => save(shell, path),
        FileRequest::Import(path, convention) => import_in_background(shell, path, convention),
        FileRequest::Export(path, convention, camera) => {
            export(shell, &path, None, &convention, camera.as_ref());
        }
        FileRequest::ExportSelection(path, node, convention, camera) => {
            export(shell, &path, Some(node), &convention, camera.as_ref());
        }
        FileRequest::Pick(spec) => pick(shell, &spec, window),
        FileRequest::SaveTemplate(path) => user_templates::save(shell, &path),
        FileRequest::OpenTemplate(path) => open_in_background_as(shell, path, true),
        FileRequest::DeleteTemplate(path) => user_templates::delete(shell, &path),
        FileRequest::ListTemplates => user_templates::refresh(shell),
    }
    true
}

/// Opens the system file picker (its worker answers the shell, which stays responsive).
fn pick(shell: &mut Shell, spec: &PickSpec, window: &Window) {
    match dialog::pick(spec, Some(window)) {
        Ok(receiver) => shell.picker_opened(receiver),
        Err(err) => shell.picker_failed(FileFailure::WorkerStart(err)),
    }
}

/// Opens the project named by `SPACE3D_OPEN_PROJECT`, if set.
pub fn open_from_env(shell: &mut Shell) {
    if let Some(path) = std::env::var_os(OPEN_ENV).filter(|p| !p.is_empty()) {
        open(shell, PathBuf::from(path));
    }
}

/// Imports the model named by `SPACE3D_IMPORT_MODEL`, if set.
pub fn import_from_env(shell: &mut Shell) {
    if let Some(path) = std::env::var_os(IMPORT_ENV).filter(|p| !p.is_empty()) {
        import(shell, Path::new(&path), &ModelConvention::SCENE);
    }
}

/// Reads the project on a worker thread: the shell shows a cancellable window meanwhile and
/// installs the scene when it arrives. Booleans are left to the stack workers (deferred scene).
pub(crate) fn open_in_background_as(shell: &mut Shell, path: PathBuf, template: bool) {
    let (sender, receiver) = std::sync::mpsc::channel();
    let worker_path = path.clone();
    let spawned = std::thread::Builder::new()
        .name("open-project".into())
        .spawn(move || {
            let outcome = load_project_deferred(&worker_path).inspect(|scene| {
                tracing::info!(
                    "project opened: {} ({} nodes)",
                    worker_path.display(),
                    scene.len()
                );
            });
            // The receiver is gone when the user cancelled: nobody to tell.
            let _ = sender.send(outcome);
        });
    match spawned {
        Ok(_) if template => shell.template_loading(path, receiver),
        Ok(_) => shell.project_loading(path, receiver),
        Err(err) => shell.file_failed(FileOp::Open, FileFailure::WorkerStart(err)),
    }
}

/// Reads the project at once (startup, dev tools): booleans are computed before it returns.
fn open(shell: &mut Shell, path: PathBuf) {
    match load_project(&path) {
        Ok(scene) => {
            tracing::info!("project opened: {} ({} nodes)", path.display(), scene.len());
            shell.project_loaded(scene, path);
        }
        Err(err) => shell.file_failed(FileOp::Open, err),
    }
}

fn save(shell: &mut Shell, path: PathBuf) {
    match save_project(&path, shell.scene()) {
        Ok(()) => {
            tracing::info!("project saved: {}", path.display());
            shell.project_saved(path);
        }
        Err(err) => shell.file_failed(FileOp::Save, err),
    }
}

/// Reads and parses the model on a worker: the shell shows a cancellable window meanwhile and
/// adds the model to the scene when it arrives.
fn import_in_background(shell: &mut Shell, path: PathBuf, convention: ModelConvention) {
    let (sender, receiver) = std::sync::mpsc::channel();
    let worker_path = path.clone();
    let spawned = std::thread::Builder::new()
        .name("import-model".into())
        .spawn(move || {
            let outcome = import_model_with(&worker_path, &convention).inspect(|model| {
                tracing::info!(
                    "model read: {} ({:?})",
                    worker_path.display(),
                    model.summary
                );
            });
            // The receiver is gone when the user cancelled: nobody to tell.
            let _ = sender.send(outcome);
        });
    match spawned {
        Ok(_) => shell.model_loading(path, receiver),
        Err(err) => shell.file_failed(FileOp::Import, FileFailure::WorkerStart(err)),
    }
}

/// Reads the model at once (startup, dev tools).
fn import(shell: &mut Shell, path: &Path, convention: &ModelConvention) {
    match import_model_with(path, convention) {
        Ok(model) => {
            tracing::info!("model imported: {} ({:?})", path.display(), model.summary);
            shell.model_imported(model, path);
        }
        Err(err) => shell.file_failed(FileOp::Import, err),
    }
}

fn export(
    shell: &mut Shell,
    path: &Path,
    only: Option<NodeId>,
    convention: &ModelConvention,
    camera: Option<&ExportCamera>,
) {
    let result = match only {
        Some(node) => export_selection_with_camera(path, shell.scene(), node, convention, camera),
        None => export_model_with_camera(path, shell.scene(), convention, camera),
    };
    match result {
        Ok(summary) => {
            tracing::info!("model exported: {} ({summary:?})", path.display());
            shell.model_exported(&summary, path);
        }
        Err(err) => shell.file_failed(FileOp::Export, err),
    }
}

#[cfg(test)]
#[path = "project_file_tests.rs"]
mod tests;
