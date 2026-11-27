//! Status bar messages after a model import or export.

use std::path::Path;

use space3d_i18n::{t, t_args};
use space3d_io::{ExportSummary, ImportSummary};

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// Status bar message after a successful import, with what was unusual about the file and what
/// came with it (materials added to the library, materials the file named but never defined).
pub fn import_done(summary: &ImportSummary, path: &Path) -> String {
    let count = |n: usize| n.to_string();
    let mut text = t_args(
        "import-done",
        &[
            ("file", &file_name(path)),
            ("meshes", &count(summary.meshes)),
            ("faces", &count(summary.faces)),
        ],
    );
    let notes = [
        ("import-note-camera", usize::from(summary.view_camera)),
        ("import-note-cameras-ignored", summary.ignored_cameras),
        ("import-note-lights", summary.lights),
        ("import-note-lights-adjusted", summary.adjusted_lights),
        ("import-note-materials", summary.materials),
        ("import-note-images", summary.images),
        ("import-note-images-skipped", summary.skipped_images),
        ("import-note-unresolved", summary.unresolved_materials),
        ("import-note-uvs", summary.uv_meshes),
        ("import-note-normals", summary.normal_meshes),
        ("import-note-instances", summary.shared_meshes),
        ("import-note-repaired", summary.repaired_meshes),
        ("import-note-split", summary.split_meshes),
        ("import-note-dropped", summary.dropped_faces),
    ];
    for (key, n) in notes {
        if n > 0 {
            text += " ";
            text += &t_args(key, &[("count", &count(n))]);
        }
    }
    text
}

/// Status bar message after a successful export.
pub fn export_done(summary: &ExportSummary, path: &Path) -> String {
    let mut text = t_args(
        "export-done",
        &[
            ("file", &file_name(path)),
            ("meshes", &summary.meshes.to_string()),
            ("faces", &summary.faces.to_string()),
        ],
    );
    if summary.lights > 0 {
        text += " ";
        text += &t_args(
            "export-note-lights",
            &[("count", &summary.lights.to_string())],
        );
    }
    if summary.camera {
        text += " ";
        text += &t("export-note-camera");
    }
    if summary.images > 0 {
        text += " ";
        text += &t_args(
            "export-note-images",
            &[("count", &summary.images.to_string())],
        );
    }
    text
}

#[cfg(test)]
#[path = "exchange_tests.rs"]
mod tests;
