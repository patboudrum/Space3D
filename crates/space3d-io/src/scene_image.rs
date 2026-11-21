//! Reading a picture file for the scene's image library.

use std::path::Path;

use space3d_core::{MAX_IMAGE_FILE, SceneImage};

use crate::image_file::ImageIoError;

/// Reads a PNG file into an image of the library, named after the file. The file size, the
/// dimensions and the content are checked; a refusal is an error, never a panic.
pub fn read_scene_image(path: &Path) -> Result<SceneImage, ImageIoError> {
    let io = |source| ImageIoError::Io {
        path: path.to_path_buf(),
        source,
    };
    let codec = |message: String| ImageIoError::Codec {
        format: "PNG",
        path: path.to_path_buf(),
        message,
    };
    let size = std::fs::metadata(path).map_err(io)?.len();
    if size > MAX_IMAGE_FILE as u64 {
        return Err(codec(format!(
            "the file is {size} bytes, more than the {MAX_IMAGE_FILE} allowed"
        )));
    }
    let bytes = std::fs::read(path).map_err(io)?;
    let name: String = path
        .file_name()
        .map(|n| {
            n.to_string_lossy()
                .chars()
                .take(space3d_core::MAX_IMAGE_NAME)
                .collect()
        })
        .unwrap_or_default();
    SceneImage::from_png(name, &bytes).map_err(|e| codec(e.to_string()))
}
