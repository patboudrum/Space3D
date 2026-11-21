//! Base colour pictures in OBJ (`map_Kd` of the `.mtl`).
//!
//! Only PNG is read (the image library holds PNGs and no JPEG decoder is linked). A name is
//! looked up next to the library that wrote it and never outside that folder: a `..` is refused,
//! and an absolute path (a file made on another machine) falls back to its last component. A
//! picture that is missing, not a PNG, too big or over the limits is skipped: the material keeps
//! a plain colour. `map_Kd` options (`-s`, `-o`, `-clamp`...) are ignored: pictures repeat.
//! On export each picture a material uses is written once, as a PNG next to the `.mtl`.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use space3d_core::{
    ImageId, MAX_IMAGE_FILE, MAX_IMAGE_NAME, MAX_IMAGES, Material, Scene, SceneImage,
};

use crate::exchange::ModelIoError;
use crate::gltf_texture::{MAX_IMPORTED_PIXELS, PNG_SIGNATURE};
use crate::mtl::{self, MapRef};

/// Where a `map_Kd` name leads: the folder and a path inside it, or `None` if it must be refused.
fn locate(map: &MapRef) -> Option<(PathBuf, String)> {
    if map.file.contains('\0') {
        return None;
    }
    let normal = map.file.replace('\\', "/");
    let segments: Vec<&str> = normal
        .split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .collect();
    if segments.contains(&"..") {
        return None;
    }
    let absolute = normal.starts_with('/') || segments.first().is_some_and(|s| s.contains(':'));
    let kept: &[&str] = if absolute {
        segments.last().map_or(&[], std::slice::from_ref)
    } else {
        &segments
    };
    let leaf = kept.last()?;
    if leaf.contains(':') {
        return None;
    }
    let mut path = map.dir.clone();
    path.extend(kept);
    Some((path, (*leaf).to_owned()))
}

/// The pictures an OBJ's materials use, read once each.
#[derive(Default)]
pub(crate) struct Pictures {
    /// The pictures kept, in the order they were first used.
    pub images: Vec<SceneImage>,
    /// Where each file went in `images` (`None`: skipped).
    slot: HashMap<PathBuf, Option<usize>>,
    pixel_bytes: usize,
}

impl Pictures {
    /// Position in `images` of the picture `map` names, reading it the first time; `None` if it
    /// cannot be used.
    pub fn load(&mut self, map: &MapRef) -> Option<usize> {
        let (path, leaf) = locate(map)?;
        if let Some(&known) = self.slot.get(&path) {
            return known;
        }
        let read = self.read(&path, &leaf);
        self.slot.insert(path, read);
        read
    }

    fn read(&mut self, path: &Path, leaf: &str) -> Option<usize> {
        if self.images.len() >= MAX_IMAGES {
            return None;
        }
        let meta = std::fs::metadata(path).ok()?;
        if !meta.is_file() || meta.len() > MAX_IMAGE_FILE as u64 {
            return None;
        }
        let bytes = std::fs::read(path).ok()?;
        if !bytes.starts_with(PNG_SIGNATURE) {
            return None;
        }
        let name: String = leaf.chars().take(MAX_IMAGE_NAME).collect();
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

/// The pictures an export writes next to the library.
pub(crate) struct Written {
    /// For each material given to [`plan`], the file of its picture.
    pub files: Vec<Option<String>>,
    /// The files to write: name and PNG bytes, one per picture used.
    pub pngs: Vec<(String, Vec<u8>)>,
}

/// Names and encodes the pictures `materials` use. A file is `<prefix>_<picture name>.png`, made
/// unique and free of spaces; a picture two materials share is written once. A material whose
/// picture is gone from the scene gets none.
pub(crate) fn plan(
    scene: &Scene,
    prefix: &str,
    materials: &[&Material],
) -> Result<Written, ModelIoError> {
    let mut by_image: HashMap<ImageId, String> = HashMap::new();
    let mut taken: HashSet<String> = HashSet::new();
    let mut pngs = Vec::new();
    let mut files = Vec::with_capacity(materials.len());
    for material in materials {
        let file = match material.base_map {
            None => None,
            Some(id) => match by_image.get(&id) {
                Some(known) => Some(known.clone()),
                None => match scene.image(id) {
                    None => None,
                    Some(image) => {
                        let stem = Path::new(&image.name)
                            .file_stem()
                            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
                        let stem: String = mtl::token(&stem).chars().take(60).collect();
                        let base = format!("{prefix}_{stem}");
                        let mut name = format!("{base}.png");
                        let mut n = 1;
                        while !taken.insert(name.clone()) {
                            n += 1;
                            name = format!("{base}_{n}.png");
                        }
                        let png = image
                            .to_png()
                            .map_err(|e| ModelIoError::Encode(e.to_string()))?;
                        pngs.push((name.clone(), png));
                        by_image.insert(id, name.clone());
                        Some(name)
                    }
                },
            },
        };
        files.push(file);
    }
    Ok(Written { files, pngs })
}
