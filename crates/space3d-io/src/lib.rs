//! glTF/OBJ import-export, PNG/JPEG/EXR image I/O, project files.
//!
//! Headless: no UI or windowing dependency.

mod base64;
mod exchange;
mod gltf_export;
mod gltf_import;
mod gltf_material;
mod image_file;
mod obj;
mod project;

use std::path::Path;

use space3d_core::Scene;

pub use exchange::{
    ExportSummary, ImportSummary, ImportedModel, MAX_IMPORTED_FACES, MAX_MODEL_FILE_BYTES,
    ModelFormat, ModelIoError, ModelLimit,
};
pub use image_file::{
    ImageFormat, ImageIoError, ImageOptions, MAX_IMAGE_SIDE, Transfer, read_exr, write_image,
};
pub use project::{
    PROJECT_EXTENSION, ProjectIoError, load_project, load_project_deferred, save_project,
};

/// Reads a model file (`.glb`, `.gltf` or `.obj`, chosen by extension) into nodes that
/// [`space3d_core::ImportNodes`] can add to a scene. Nothing is trusted: sizes, indices, paths
/// and counts are checked, and a malformed file is an error, never a panic.
pub fn import_model(path: &Path) -> Result<ImportedModel, ModelIoError> {
    let format =
        ModelFormat::from_path(path).ok_or_else(|| ModelIoError::UnsupportedFormat(path.into()))?;
    let bytes = exchange::read_limited(path)?;
    let stem = path
        .file_stem()
        .map_or_else(|| "Model".into(), |s| s.to_string_lossy().into_owned());
    match format {
        ModelFormat::Glb | ModelFormat::Gltf => gltf_import::import_gltf(path, &bytes, &stem),
        ModelFormat::Obj => obj::import_obj(path, &String::from_utf8_lossy(&bytes), &stem),
    }
}

/// Writes every mesh of `scene` to `path` (format chosen by extension), atomically. The mesh
/// written for an object is the one shown in the viewport, modifiers included.
pub fn export_model(path: &Path, scene: &Scene) -> Result<ExportSummary, ModelIoError> {
    let format =
        ModelFormat::from_path(path).ok_or_else(|| ModelIoError::UnsupportedFormat(path.into()))?;
    let (bytes, summary) = match format {
        ModelFormat::Glb => gltf_export::export_gltf(scene, true)?,
        ModelFormat::Gltf => gltf_export::export_gltf(scene, false)?,
        ModelFormat::Obj => {
            let (text, summary) = obj::export_obj(scene)?;
            (text.into_bytes(), summary)
        }
    };
    exchange::write_atomic(path, &bytes).map_err(exchange::ModelIoError::io(path))?;
    Ok(summary)
}
