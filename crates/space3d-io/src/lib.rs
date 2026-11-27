//! glTF/OBJ import-export, PNG/JPEG/EXR image I/O, project files.
//!
//! Headless: no UI or windowing dependency.

mod build;
mod convention;
mod exchange;
mod gltf_camera;
mod gltf_export;
mod gltf_import;
mod gltf_light;
mod gltf_material;
mod gltf_texture;
mod image_file;
mod model_problem;
mod mtl;
mod obj;
mod obj_library;
mod obj_mtllib;
mod obj_normal;
mod obj_texture;
mod obj_uv;
mod ply;
mod project;
mod scene_image;
mod soup;
mod stl;

use std::path::Path;

use space3d_core::{NodeId, Scene};

pub use convention::{ModelConvention, UNIT_RANGE, UpAxis};
pub use exchange::{
    ExportSummary, ImportSummary, ImportedModel, MAX_IMPORTED_FACES, MAX_MODEL_FILE_BYTES,
    ModelFormat, ModelIoError, ModelLimit,
};
pub use gltf_camera::ExportCamera;
pub use image_file::{
    ImageFormat, ImageIoError, ImageOptions, MAX_IMAGE_SIDE, Transfer, read_exr, write_image,
};
pub use model_problem::ModelProblem;
pub use project::{
    PROJECT_EXTENSION, ProjectIoError, load_project, load_project_deferred, save_project,
};
pub use scene_image::read_scene_image;

/// Reads a model file (`.glb`, `.gltf`, `.obj`, `.stl` or `.ply`, chosen by extension) into nodes that
/// [`space3d_core::ImportNodes`] can add to a scene. Nothing is trusted: sizes, indices, paths
/// and counts are checked, and a malformed file is an error, never a panic.
pub fn import_model(path: &Path) -> Result<ImportedModel, ModelIoError> {
    import_model_with(path, &ModelConvention::SCENE)
}

/// [`import_model`] for a file written in another unit or with another vertical axis: the
/// top-level nodes are scaled and turned into the scene's convention.
pub fn import_model_with(
    path: &Path,
    convention: &ModelConvention,
) -> Result<ImportedModel, ModelIoError> {
    convention.check()?;
    let format =
        ModelFormat::from_path(path).ok_or_else(|| ModelIoError::UnsupportedFormat(path.into()))?;
    let bytes = exchange::read_limited(path)?;
    let stem = path
        .file_stem()
        .map_or_else(|| "Model".into(), |s| s.to_string_lossy().into_owned());
    let mut model = match format {
        ModelFormat::Glb | ModelFormat::Gltf => gltf_import::import_gltf(path, &bytes, &stem),
        ModelFormat::Obj => obj::import_obj(path, &String::from_utf8_lossy(&bytes), &stem),
        ModelFormat::Stl => stl::import_stl(path, &bytes, &stem),
        ModelFormat::Ply => ply::import_ply(path, &bytes, &stem),
    }?;
    if !convention.is_identity() {
        for root in &mut model.roots {
            root.transform = convention.to_scene(&root.transform);
        }
        model.camera = model.camera.map(|c| convention.camera_to_scene(&c));
    }
    Ok(model)
}

/// Writes only `node` and what hangs under it, with the transforms they have in the scene
/// (the node's own world transform is kept). Same format rules as [`export_model`]; an object
/// that is gone or holds no mesh is [`ModelIoError::NothingInSelection`].
pub fn export_selection(
    path: &Path,
    scene: &Scene,
    node: NodeId,
) -> Result<ExportSummary, ModelIoError> {
    export_selection_with(path, scene, node, &ModelConvention::SCENE)
}

/// [`export_selection`] in another unit and vertical axis (see [`export_model_with`]).
pub fn export_selection_with(
    path: &Path,
    scene: &Scene,
    node: NodeId,
    convention: &ModelConvention,
) -> Result<ExportSummary, ModelIoError> {
    export_selection_with_camera(path, scene, node, convention, None)
}

/// [`export_selection_with`] that also writes `camera` as a glTF camera (see
/// [`export_model_with_camera`]).
pub fn export_selection_with_camera(
    path: &Path,
    scene: &Scene,
    node: NodeId,
    convention: &ModelConvention,
    camera: Option<&ExportCamera>,
) -> Result<ExportSummary, ModelIoError> {
    let subset = scene
        .extract_subtree(node)
        .ok_or(ModelIoError::NothingInSelection)?;
    export_model_with_camera(path, &subset, convention, camera).map_err(|err| match err {
        ModelIoError::NothingToExport => ModelIoError::NothingInSelection,
        other => other,
    })
}

/// Writes every mesh of `scene` to `path` (format chosen by extension), atomically. The mesh
/// written for an object is the one shown in the viewport, modifiers included.
pub fn export_model(path: &Path, scene: &Scene) -> Result<ExportSummary, ModelIoError> {
    export_model_with(path, scene, &ModelConvention::SCENE)
}

/// [`export_model`] for a reader that wants another unit or vertical axis: the top-level nodes
/// are scaled and turned from the scene's convention into the file's (the scene is not touched).
pub fn export_model_with(
    path: &Path,
    scene: &Scene,
    convention: &ModelConvention,
) -> Result<ExportSummary, ModelIoError> {
    export_model_with_camera(path, scene, convention, None)
}

/// [`export_model_with`] that also writes `camera` (a pose in the scene's own units and axes) as
/// a perspective camera node of a glTF file. An OBJ file has no cameras: it is left out. A camera
/// alone is not something to export: a scene without mesh or light is still refused.
pub fn export_model_with_camera(
    path: &Path,
    scene: &Scene,
    convention: &ModelConvention,
    camera: Option<&ExportCamera>,
) -> Result<ExportSummary, ModelIoError> {
    convention.check()?;
    let camera = camera.map(|c| convention.camera_to_file(c));
    let camera = camera.as_ref();
    let converted;
    let scene = if convention.is_identity() {
        scene
    } else {
        converted = scene.with_root_transforms(|t| convention.to_file(t));
        &converted
    };
    let format =
        ModelFormat::from_path(path).ok_or_else(|| ModelIoError::UnsupportedFormat(path.into()))?;
    let (bytes, summary) = match format {
        ModelFormat::Glb => gltf_export::export_gltf(scene, true, camera)?,
        ModelFormat::Gltf => gltf_export::export_gltf(scene, false, camera)?,
        ModelFormat::Stl => stl::export_stl(scene)?,
        ModelFormat::Ply => ply::export_ply(scene)?,
        ModelFormat::Obj => {
            // Next to the `.obj`, named after it, without spaces (readers split on them).
            let stem = path
                .file_stem()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            let name = format!("{}.mtl", mtl::token(&stem));
            let library = path.with_file_name(&name);
            let export = obj::export_obj(scene, &name)?;
            // The pictures and the library go first: if the `.obj` then fails, nothing refers to
            // a missing file. A picture is named after the `.obj`, so no other file is replaced.
            for (file, png) in &export.pictures {
                let target = path.with_file_name(file);
                exchange::write_atomic(&target, png)
                    .map_err(exchange::ModelIoError::io(&target))?;
            }
            if let Some(text) = &export.mtl {
                exchange::write_atomic(&library, text.as_bytes())
                    .map_err(exchange::ModelIoError::io(&library))?;
            }
            (export.obj.into_bytes(), export.summary)
        }
    };
    exchange::write_atomic(path, &bytes).map_err(exchange::ModelIoError::io(path))?;
    Ok(summary)
}
