//! Embedded PNG thumbnails (templates, assistant choices, material presets): decoded and uploaded
//! to the GPU the first time they are drawn.

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use space3d_core::SceneImage;

/// An embedded file as a slice (a tuple field does not coerce the array by itself).
pub(crate) const fn bytes(file: &'static [u8]) -> &'static [u8] {
    file
}

/// Decodes a PNG thumbnail and uploads it as the texture `<family>-<id>`; `None` (logged) if the
/// file is unreadable.
pub(crate) fn upload(ctx: &Context, family: &str, id: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let image = match SceneImage::from_png(id, bytes) {
        Ok(image) => image,
        Err(err) => {
            tracing::error!("{family} thumbnail {id}: {err}");
            return None;
        }
    };
    let size = [image.width() as usize, image.height() as usize];
    let color = ColorImage::from_rgba_unmultiplied(size, image.rgba());
    Some(ctx.load_texture(format!("{family}-{id}"), color, TextureOptions::LINEAR))
}
