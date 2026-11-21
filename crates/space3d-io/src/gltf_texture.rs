//! Base colour textures in glTF 2.0 (`pbrMetallicRoughness.baseColorTexture`).
//!
//! Only the base colour map travels, and only as a PNG: the scene's image library holds PNGs
//! and no JPEG decoder is linked yet, so a JPEG (or any picture that cannot be read) is skipped
//! and its material keeps a plain colour. A texture that reads its UVs from a set other than
//! `TEXCOORD_0` is skipped too, since the meshes keep a single set. Wrapping and filtering
//! (`sampler`) and `KHR_texture_transform` are not read: pictures always repeat, bilinear.

use std::collections::HashMap;
use std::path::Path;

use gltf::image::Source;
use serde_json::{Value, json};
use space3d_core::{
    ImageId, MAX_IMAGE_FILE, MAX_IMAGE_NAME, MAX_IMAGES, Scene, SceneImage, base64,
};

use crate::exchange::ModelIoError;
use crate::gltf_export::Buffers;
use crate::gltf_import::sibling;

/// Most decoded pixel bytes one import keeps (a file of many large pictures cannot exhaust memory).
pub(crate) const MAX_IMPORTED_PIXELS: usize = 256 << 20;
pub(crate) const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// The pictures of a glTF document that materials use, read once each.
#[derive(Default)]
pub(crate) struct Pictures {
    /// The pictures kept, in the order they were first used.
    pub images: Vec<SceneImage>,
    /// Where each glTF image went in `images` (`None`: skipped).
    slot: HashMap<usize, Option<usize>>,
    /// Materials whose picture could not be used.
    pub skipped: usize,
    pixel_bytes: usize,
}

impl Pictures {
    /// Position in `images` of the base colour picture of `source`, reading it the first time.
    /// `None` when the material has no picture or it cannot be used (counted in `skipped`).
    pub fn base_map(
        &mut self,
        path: &Path,
        buffers: &[Vec<u8>],
        source: &gltf::Material,
    ) -> Option<usize> {
        let info = source.pbr_metallic_roughness().base_color_texture()?;
        let image = info.texture().source();
        let slot = if info.tex_coord() == 0 {
            match self.slot.get(&image.index()) {
                Some(&known) => known,
                None => {
                    let read = self.read(path, buffers, &image);
                    self.slot.insert(image.index(), read);
                    read
                }
            }
        } else {
            None
        };
        // Counted once per material that wanted a picture and got none.
        self.skipped += usize::from(slot.is_none());
        slot
    }

    fn read(&mut self, path: &Path, buffers: &[Vec<u8>], image: &gltf::Image) -> Option<usize> {
        if self.images.len() >= MAX_IMAGES {
            return None;
        }
        // The parser unwraps a view or a `mimeType` a broken file leaves out: that panic must
        // cost the texture, not the whole model.
        let source =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| image.source())).ok()?;
        let name = image_name(image, &source);
        let bytes = match source {
            Source::View { view, .. } => {
                let end = view.offset().checked_add(view.length())?;
                buffers
                    .get(view.buffer().index())?
                    .get(view.offset()..end)?
                    .to_vec()
            }
            Source::Uri { uri, .. } => match uri.strip_prefix("data:") {
                Some(rest) => base64::decode(rest.split_once(";base64,")?.1)?,
                None => {
                    let file = sibling(path, uri).ok()?;
                    if std::fs::metadata(&file).ok()?.len() > MAX_IMAGE_FILE as u64 {
                        return None;
                    }
                    std::fs::read(file).ok()?
                }
            },
        };
        if !bytes.starts_with(PNG_SIGNATURE) {
            return None;
        }
        let picture = SceneImage::from_png(name, &bytes).ok()?;
        let size = picture.rgba().len();
        if self.pixel_bytes + size > MAX_IMPORTED_PIXELS {
            return None;
        }
        self.pixel_bytes += size;
        self.images.push(picture);
        Some(self.images.len() - 1)
    }
}

/// The picture's own name, else the name of its file, else its position.
fn image_name(image: &gltf::Image, source: &Source) -> String {
    let name = image.name().filter(|n| !n.is_empty()).map(str::to_owned);
    let from_uri = || match source {
        Source::Uri { uri, .. } if !uri.starts_with("data:") => uri
            .rsplit('/')
            .next()
            .filter(|n| !n.is_empty())
            .map(str::to_owned),
        _ => None,
    };
    name.or_else(from_uri)
        .unwrap_or_else(|| format!("Image {}", image.index()))
        .chars()
        .take(MAX_IMAGE_NAME)
        .collect()
}

/// The pictures written by an export, each once, as glTF `images` and `textures`.
#[derive(Default)]
pub(crate) struct Written {
    images: Vec<Value>,
    textures: Vec<Value>,
    slot: HashMap<ImageId, usize>,
}

impl Written {
    /// The glTF texture of library image `id`, writing its PNG into `out` the first time. `None`
    /// if the scene has no such image.
    pub fn texture(
        &mut self,
        scene: &Scene,
        id: ImageId,
        out: &mut Buffers,
    ) -> Result<Option<usize>, ModelIoError> {
        if let Some(&slot) = self.slot.get(&id) {
            return Ok(Some(slot));
        }
        let Some(image) = scene.image(id) else {
            return Ok(None);
        };
        let png = image
            .to_png()
            .map_err(|e| ModelIoError::Encode(e.to_string()))?;
        let view = out.blob(&png);
        self.images.push(json!({
            "name": image.name,
            "mimeType": "image/png",
            "bufferView": view,
        }));
        self.textures
            .push(json!({ "source": self.images.len() - 1 }));
        self.slot.insert(id, self.textures.len() - 1);
        Ok(Some(self.textures.len() - 1))
    }

    /// How many pictures were written.
    pub fn len(&self) -> usize {
        self.images.len()
    }

    /// Adds `images` and `textures` to the document (glTF forbids empty arrays).
    pub fn add_to(self, document: &mut Value) {
        if !self.images.is_empty() {
            document["images"] = json!(self.images);
            document["textures"] = json!(self.textures);
        }
    }
}
