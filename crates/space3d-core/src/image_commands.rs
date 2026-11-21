//! The image library of a scene and the undo-able commands that edit it.
//!
//! Like materials, images have ids that are never reused, so a command that names one stays valid
//! across undo / redo. Removing an image clears the base map of every material that used it;
//! undoing puts them back.

use crate::command::Command;
use crate::image_library::{ImageId, MAX_IMAGES, SceneImage};
use crate::material::{MaterialId, invalid};
use crate::scene::{Scene, SceneError};

impl Scene {
    /// The image with this id.
    pub fn image(&self, id: ImageId) -> Option<&SceneImage> {
        self.images.get(&id)
    }

    /// The whole image library, ordered by id.
    pub fn images(&self) -> impl Iterator<Item = (ImageId, &SceneImage)> {
        self.images.iter().map(|(&id, i)| (id, i))
    }

    /// Number of images in the library.
    pub fn image_count(&self) -> usize {
        self.images.len()
    }

    /// Reserves a fresh image id (never reused, so calling this without using it is harmless).
    pub fn allocate_image_id(&mut self) -> ImageId {
        let id = ImageId::from_raw(self.next_image);
        self.next_image += 1;
        id
    }

    /// Makes sure future ids are at least `next` (restoring the counter of a saved scene).
    pub(crate) fn raise_next_image(&mut self, next: u32) {
        self.next_image = self.next_image.max(next);
    }

    /// The materials whose base colour map is image `id`, in id order.
    pub fn image_uses(&self, id: ImageId) -> Vec<MaterialId> {
        self.materials()
            .filter(|(_, m)| m.base_map == Some(id))
            .map(|(m, _)| m)
            .collect()
    }
}

/// Adds an image to the library.
#[derive(Debug, Clone)]
pub struct AddImage {
    id: ImageId,
    image: SceneImage,
    /// The material that takes the new image as its base map, and the map it had.
    used_by: Option<(MaterialId, Option<ImageId>)>,
}

impl AddImage {
    /// Adds `image` under `id` (reserved beforehand with [`Scene::allocate_image_id`]).
    pub fn new(id: ImageId, image: SceneImage) -> Self {
        Self {
            id,
            image,
            used_by: None,
        }
    }

    /// Also makes the new image the base map of `material`, in the same undo step.
    pub fn used_by(mut self, material: MaterialId) -> Self {
        self.used_by = Some((material, None));
        self
    }
}

impl Command for AddImage {
    fn label_key(&self) -> &'static str {
        "scene.add_image"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        if scene.images.len() >= MAX_IMAGES {
            return Err(invalid(format!("at most {MAX_IMAGES} images")));
        }
        if scene.images.contains_key(&self.id) {
            return Err(invalid(format!("image {} already exists", self.id.raw())));
        }
        if let Some((material, _)) = self.used_by
            && !scene.materials.contains_key(&material)
        {
            return Err(SceneError::MaterialNotFound(material.raw()));
        }
        scene.images.insert(self.id, self.image.clone());
        scene.raise_next_image(self.id.raw() + 1);
        if let Some((material, previous)) = &mut self.used_by
            && let Some(m) = scene.materials.get_mut(material)
        {
            *previous = m.base_map.replace(self.id);
        }
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        if let Some((material, previous)) = self.used_by
            && let Some(m) = scene.materials.get_mut(&material)
        {
            m.base_map = previous;
        }
        scene
            .images
            .remove(&self.id)
            .map(drop)
            .ok_or(SceneError::ImageNotFound(self.id.raw()))
    }
}

/// Deletes an image; the materials that used it lose their base map.
#[derive(Debug, Clone)]
pub struct RemoveImage {
    id: ImageId,
    removed: Option<(SceneImage, Vec<MaterialId>)>,
}

impl RemoveImage {
    /// Deletes image `id`.
    pub fn new(id: ImageId) -> Self {
        Self { id, removed: None }
    }
}

impl Command for RemoveImage {
    fn label_key(&self) -> &'static str {
        "scene.remove_image"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let uses = scene.image_uses(self.id);
        let image = scene
            .images
            .remove(&self.id)
            .ok_or(SceneError::ImageNotFound(self.id.raw()))?;
        for material in &uses {
            if let Some(m) = scene.materials.get_mut(material) {
                m.base_map = None;
            }
        }
        self.removed = Some((image, uses));
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let (image, uses) = self.removed.take().ok_or(SceneError::NotApplied)?;
        scene.images.insert(self.id, image);
        for material in uses {
            if let Some(m) = scene.materials.get_mut(&material) {
                m.base_map = Some(self.id);
            }
        }
        Ok(())
    }
}
