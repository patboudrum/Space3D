//! Texts of the failures of the disk operations (open, save, import, export).
//!
//! `ProjectIoError`, `ProjectError` and `ModelIoError` have English messages, for the log; this
//! is where every variant becomes a sentence in the selected language. The `match`es are
//! exhaustive, except on `std::io::ErrorKind` (non-exhaustive by design: other kinds quote the
//! system's own message). What a parser says about the content of a file stays as it wrote it,
//! inside a translated sentence.

use std::io::ErrorKind;
use std::path::Path;

use space3d_core::ProjectError;
use space3d_i18n::{t, t_args};
use space3d_io::ProjectIoError;
use space3d_io::{MAX_IMPORTED_FACES, MAX_MODEL_FILE_BYTES, ModelIoError, ModelLimit, UNIT_RANGE};

use super::errors::mesh_error;
use super::image_errors::image_io_error;
use super::model_problems::model_problem;
use super::scene_errors::scene_error;
use crate::shell::FileFailure;

fn at(key: &str, path: &Path) -> String {
    t_args(key, &[("path", &path.display().to_string())])
}

fn with_detail(key: &str, detail: &str) -> String {
    t_args(key, &[("detail", detail)])
}

/// What the file system refused, in the selected language.
pub(super) fn io_error(path: &Path, source: &std::io::Error) -> String {
    let key = match source.kind() {
        ErrorKind::NotFound => "error-io-not-found",
        ErrorKind::PermissionDenied => "error-io-denied",
        ErrorKind::AlreadyExists => "error-io-exists",
        ErrorKind::IsADirectory => "error-io-is-dir",
        ErrorKind::NotADirectory => "error-io-not-dir",
        ErrorKind::StorageFull => "error-io-full",
        ErrorKind::ReadOnlyFilesystem => "error-io-read-only",
        ErrorKind::InvalidData => "error-io-invalid-data",
        // The system's message (in its own language) is all there is to say.
        _ => {
            return t_args(
                "error-io-other",
                &[
                    ("path", &path.display().to_string()),
                    ("detail", &source.to_string()),
                ],
            );
        }
    };
    at(key, path)
}

fn project_error(error: &ProjectError) -> String {
    let n = |value: &dyn ToString| value.to_string();
    match error {
        ProjectError::Malformed(detail) => with_detail("error-project-malformed", detail),
        ProjectError::NotAProject => t("error-project-not-a-project"),
        ProjectError::MissingVersion => t("error-project-missing-version"),
        ProjectError::TooOld { found, min } => t_args(
            "error-project-too-old",
            &[("found", &n(found)), ("min", &n(min))],
        ),
        ProjectError::TooNew { found, current } => t_args(
            "error-project-too-new",
            &[("found", &n(found)), ("current", &n(current))],
        ),
        ProjectError::Migration { from, reason } => t_args(
            "error-project-migration",
            &[("from", &n(from)), ("reason", reason)],
        ),
        ProjectError::Invalid(detail) => with_detail("error-project-invalid", detail),
        ProjectError::NonFinite(node) => t_args("error-project-non-finite", &[("node", &n(node))]),
    }
}

fn project_io_error(error: &ProjectIoError) -> String {
    match error {
        ProjectIoError::Io { path, source } => io_error(path, source),
        ProjectIoError::Project { path, source } => t_args(
            "error-project-file",
            &[
                ("path", &path.display().to_string()),
                ("reason", &project_error(source)),
            ],
        ),
    }
}

fn limit(limit: ModelLimit) -> String {
    match limit {
        ModelLimit::Vertices => t("error-model-limit-vertices"),
        ModelLimit::Faces => t_args(
            "error-model-limit-faces",
            &[("limit", &MAX_IMPORTED_FACES.to_string())],
        ),
        ModelLimit::Geometry => t("error-model-limit-geometry"),
    }
}

fn model_io_error(error: &ModelIoError) -> String {
    match error {
        ModelIoError::Io { path, source } => io_error(path, source),
        ModelIoError::UnsupportedFormat(path) => at("error-model-unsupported", path),
        ModelIoError::FileTooLarge { path, size } => {
            const MIB: u64 = 1024 * 1024;
            t_args(
                "error-model-file-too-large",
                &[
                    ("path", &path.display().to_string()),
                    ("size", &(size / MIB).to_string()),
                    ("limit", &(MAX_MODEL_FILE_BYTES / MIB).to_string()),
                ],
            )
        }
        ModelIoError::Invalid { path, problem } => t_args(
            "error-model-invalid",
            &[
                ("path", &path.display().to_string()),
                ("reason", &model_problem(problem)),
            ],
        ),
        ModelIoError::NothingToImport => t("error-model-nothing-import"),
        ModelIoError::NothingToExport => t("error-model-nothing-export"),
        ModelIoError::NothingInSelection => t("error-model-nothing-selection"),
        ModelIoError::TooLarge(what) => limit(*what),
        ModelIoError::Mesh(error) => mesh_error(error),
        ModelIoError::NotFinite { node: Some(node) } => {
            t_args("error-model-not-finite-node", &[("node", node)])
        }
        ModelIoError::NotFinite { node: None } => t("error-model-not-finite"),
        ModelIoError::InvalidUnit { unit } => t_args(
            "error-model-invalid-unit",
            &[
                ("unit", &unit.to_string()),
                ("low", &UNIT_RANGE.0.to_string()),
                ("high", &UNIT_RANGE.1.to_string()),
            ],
        ),
        ModelIoError::Encode(detail) => with_detail("error-model-encode", detail),
    }
}

/// The reason of a failed disk operation in the selected language.
pub fn file_failure(failure: &FileFailure) -> String {
    match failure {
        FileFailure::Project(error) => project_io_error(error),
        FileFailure::Model(error) => model_io_error(error),
        FileFailure::Picture(error) => image_io_error(error),
        FileFailure::Scene(error) => scene_error(error),
        FileFailure::WorkerStart(source) => {
            with_detail("error-file-worker-start", &source.to_string())
        }
        FileFailure::WorkerStopped => t("error-file-worker-stopped"),
    }
}

fn sentence(key: &str, failure: &FileFailure) -> String {
    t_args(key, &[("error", &file_failure(failure))])
}

/// Status bar message when opening a project fails.
pub fn open_failed(failure: &FileFailure) -> String {
    sentence("open-failed", failure)
}

/// Status bar message when saving a project fails.
pub fn save_failed(failure: &FileFailure) -> String {
    sentence("save-failed", failure)
}

/// Status bar message when importing a model fails.
pub fn import_failed(failure: &FileFailure) -> String {
    sentence("import-failed", failure)
}

/// Status bar message when loading a picture into the image library fails.
pub fn image_load_failed(failure: &FileFailure) -> String {
    sentence("image-load-failed", failure)
}

/// Status bar message when exporting a model fails.
pub fn export_failed(failure: &FileFailure) -> String {
    sentence("export-failed", failure)
}

#[cfg(test)]
#[path = "file_errors_tests.rs"]
mod tests;
