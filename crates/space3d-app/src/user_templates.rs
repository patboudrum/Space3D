//! The user's templates on disk (ADR-0182): `<config>/templates/<name>.s3d` + `<name>.png`.
//! The shell asks, this module reads, writes and deletes, and tells the shell what is there.

use std::path::{Path, PathBuf};

use space3d_io::PROJECT_EXTENSION;
use space3d_ui::{Shell, UserTemplate};

/// The folder of the user's templates inside the configuration folder.
pub fn dir() -> Option<PathBuf> {
    space3d_platform::config_dir().map(|d| d.join("templates"))
}

/// The templates in `dir`, sorted by name without regard to case (an unreadable or missing
/// folder: none). A project file is a template; its thumbnail is the PNG of the same name, if
/// it can be read.
pub fn scan(dir: &Path) -> Vec<UserTemplate> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<UserTemplate> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case(PROJECT_EXTENSION))
        })
        .filter_map(|path| {
            let name = path.file_stem()?.to_string_lossy().into_owned();
            let thumbnail = std::fs::read(path.with_extension("png")).ok();
            Some(UserTemplate { name, thumbnail })
        })
        .collect();
    found.sort_by_key(|t| (t.name.to_lowercase(), t.name.clone()));
    found
}

/// Tells the shell where the templates are and which ones there are.
pub fn refresh(shell: &mut Shell) {
    let dir = dir();
    shell.set_user_templates_dir(dir.clone());
    shell.set_user_templates(dir.map(|d| scan(&d)).unwrap_or_default());
}

/// Deletes the project file of the template at `path` and its thumbnail, then lists again.
pub fn delete(shell: &mut Shell, path: &Path) {
    if let Some(dir) = dir() {
        delete_files(&dir, path);
    }
    refresh(shell);
}

/// Deletes the template at `path` and its thumbnail. Only a project file directly inside `dir`
/// is ever deleted (the path comes from the shell, but a delete deserves a second look).
/// Returns whether the project file is gone.
fn delete_files(dir: &Path, path: &Path) -> bool {
    let is_project = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(PROJECT_EXTENSION));
    if path.parent() != Some(dir) || !is_project {
        tracing::error!("refusing to delete {}: not a user template", path.display());
        return false;
    }
    let mut gone = false;
    for file in [path.to_path_buf(), path.with_extension("png")] {
        match std::fs::remove_file(&file) {
            Ok(()) => gone = true,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => tracing::error!("cannot delete {}: {err}", file.display()),
        }
    }
    tracing::info!("template deleted: {}", path.display());
    gone && !path.exists()
}

/// Writes the scene to the template file at `path` (the project stays untitled).
pub fn save(shell: &mut Shell, path: &Path) {
    match space3d_io::save_project(path, shell.scene()) {
        Ok(()) => {
            tracing::info!("template saved: {}", path.display());
            shell.template_project_saved(path);
        }
        Err(err) => shell.template_save_failed(err),
    }
}

#[cfg(test)]
#[path = "user_templates_tests.rs"]
mod tests;
