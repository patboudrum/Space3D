//! Texts of the "Export image" dialog, its progress and its result.

use space3d_i18n::{t, t_args};

use super::image_errors::image_failure;
use crate::shell::{ImageFailure, ImagePass};

/// File menu entry.
pub fn menu() -> String {
    t("image-export-menu")
}

/// Title of the dialog.
pub fn title() -> String {
    t("image-export-title")
}

/// Label of the resolution list.
pub fn size_label() -> String {
    t("image-export-size")
}

/// Explanation under the list: tiles, memory, anti-aliasing.
pub fn hint() -> String {
    t("image-export-hint")
}

/// Dialog button: start the export.
pub fn button() -> String {
    t("image-export-button")
}

/// Entry `index` of the resolution list, `name (w × h)`.
pub fn size_option(index: usize, [width, height]: [u32; 2]) -> String {
    let name = t(match index {
        0 => "image-size-hd",
        1 => "image-size-4k",
        2 => "image-size-8k",
        _ => "image-size-square",
    });
    format!("{name} ({width} × {height})")
}

/// Label of the list of passes.
pub fn passes_label() -> String {
    t("image-export-passes")
}

/// Name of a pass, as the dialog's check box says it.
pub fn pass(pass: ImagePass) -> String {
    t(&format!("image-pass-{}", key(pass)))
}

/// What a pass contains and how it is stored (the tooltip of its box).
pub fn pass_hint(pass: ImagePass) -> String {
    t(&format!("image-pass-{}-hint", key(pass)))
}

fn key(pass: ImagePass) -> &'static str {
    match pass {
        ImagePass::Beauty => "beauty",
        ImagePass::Depth => "depth",
        ImagePass::Normal => "normal",
        ImagePass::Emission => "emission",
        ImagePass::Id => "id",
        ImagePass::Ao => "ao",
    }
}

/// Message of the progress window.
pub fn progress(percent: u32) -> String {
    t_args(
        "image-export-progress",
        &[("percent", &percent.to_string())],
    )
}

/// Status bar: the image was written.
pub fn done(path: &std::path::Path, [width, height]: [u32; 2]) -> String {
    let file = path.file_name().unwrap_or_default().to_string_lossy();
    t_args(
        "image-export-done",
        &[
            ("file", &file),
            ("width", &width.to_string()),
            ("height", &height.to_string()),
        ],
    )
}

/// Status bar: the export failed.
pub fn failed(failure: &ImageFailure) -> String {
    t_args("image-export-failed", &[("error", &image_failure(failure))])
}

/// Status bar: the user cancelled.
pub fn cancelled() -> String {
    t("image-export-cancelled")
}
