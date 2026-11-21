//! On-disk form of the image library (format version 31): each picture is a base64 PNG.

use serde::{Deserialize, Serialize};

use super::ProjectError;
use crate::base64;
use crate::image_library::{ImageId, SceneImage};
use crate::scene::Scene;

/// One image of the library.
#[derive(Serialize, Deserialize)]
pub(super) struct ImageDoc {
    id: u32,
    name: String,
    /// The picture as a PNG file, base64 encoded.
    png: String,
}

impl ImageDoc {
    /// Every image of `scene`.
    pub(super) fn all(scene: &Scene) -> Result<Vec<Self>, ProjectError> {
        scene
            .images()
            .map(|(id, image)| {
                let png = image.to_png().map_err(|e| {
                    ProjectError::Invalid(format!("image {} cannot be saved: {e}", id.raw()))
                })?;
                Ok(Self {
                    id: id.raw(),
                    name: image.name.clone(),
                    png: base64::encode(&png),
                })
            })
            .collect()
    }

    pub(super) fn to_image(&self) -> Result<(ImageId, SceneImage), ProjectError> {
        let invalid = |reason: String| {
            ProjectError::Invalid(format!("image {} is invalid: {reason}", self.id))
        };
        let bytes =
            base64::decode(&self.png).ok_or_else(|| invalid("its data is not base64".into()))?;
        let image =
            SceneImage::from_png(self.name.clone(), &bytes).map_err(|e| invalid(e.to_string()))?;
        Ok((ImageId::from_raw(self.id), image))
    }
}
