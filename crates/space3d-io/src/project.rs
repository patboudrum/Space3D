//! Project files on disk: atomic save, validated load.
//!
//! The format itself (versions, migrations) lives in `space3d-core`.

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use space3d_core::{ProjectError, Scene, scene_from_json, scene_from_json_deferred, scene_to_json};
use thiserror::Error;

/// File extension of Space3D projects (without the dot).
pub const PROJECT_EXTENSION: &str = "space3d";

/// Why a project file could not be saved or loaded.
#[derive(Debug, Error)]
pub enum ProjectIoError {
    /// The file system refused the operation.
    #[error("{}: {source}", .path.display())]
    Io {
        /// File or directory concerned.
        path: PathBuf,
        /// Underlying error.
        source: std::io::Error,
    },
    /// The content is not a usable project.
    #[error("{}: {source}", .path.display())]
    Project {
        /// File concerned.
        path: PathBuf,
        /// What is wrong with the content.
        source: ProjectError,
    },
}

fn io_err(path: &Path) -> impl FnOnce(std::io::Error) -> ProjectIoError + '_ {
    move |source| ProjectIoError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// Writes the scene to `path` atomically: the data goes to a temporary file next to it, is
/// flushed to disk, then renamed over the target. A crash or a full disk therefore never
/// leaves a half-written project, and an existing file stays intact on failure.
pub fn save_project(path: &Path, scene: &Scene) -> Result<(), ProjectIoError> {
    let text = scene_to_json(scene).map_err(|source| ProjectIoError::Project {
        path: path.to_path_buf(),
        source,
    })?;
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir).map_err(io_err(dir))?;
    }
    let mut tmp_name = path.file_name().unwrap_or_default().to_os_string();
    tmp_name.push(".tmp");
    let tmp = path.with_file_name(tmp_name);
    let written = fs::File::create(&tmp).and_then(|mut file| {
        file.write_all(text.as_bytes())?;
        file.sync_all()
    });
    if let Err(source) = written {
        let _ = fs::remove_file(&tmp);
        return Err(io_err(&tmp)(source));
    }
    fs::rename(&tmp, path).map_err(|source| {
        let _ = fs::remove_file(&tmp);
        io_err(path)(source)
    })
}

/// Reads and validates a project file (older supported versions are migrated).
pub fn load_project(path: &Path) -> Result<Scene, ProjectIoError> {
    load(path, scene_from_json)
}

/// [`load_project`] for a scene whose booleans are computed by workers: reading the file never
/// runs one, so it can be done on any thread without a long wait (ADR-0146).
pub fn load_project_deferred(path: &Path) -> Result<Scene, ProjectIoError> {
    load(path, scene_from_json_deferred)
}

fn load(
    path: &Path,
    parse: fn(&str) -> Result<Scene, ProjectError>,
) -> Result<Scene, ProjectIoError> {
    let text = fs::read_to_string(path).map_err(io_err(path))?;
    parse(&text).map_err(|source| ProjectIoError::Project {
        path: path.to_path_buf(),
        source,
    })
}
