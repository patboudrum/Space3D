//! Texts of the compositing export bar.

use space3d_i18n::t;
use space3d_io::ImageFormat;

/// A fixed text of the export bar in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportText {
    Path,
    Format,
    Quality,
    Passes,
    PassesHint,
    PassesWait,
    Button,
    Hint,
    Busy,
}

/// The text for `text`.
pub fn composite_export(text: ExportText) -> String {
    t(match text {
        ExportText::Path => "composite-export-path",
        ExportText::Format => "composite-export-format",
        ExportText::Quality => "composite-export-quality",
        ExportText::Passes => "composite-export-passes",
        ExportText::PassesHint => "composite-export-passes-hint",
        ExportText::PassesWait => "composite-export-passes-wait",
        ExportText::Button => "composite-export-button",
        ExportText::Hint => "composite-export-hint",
        ExportText::Busy => "composite-export-busy",
    })
}

/// Name of a file format in the list.
pub fn image_format(format: ImageFormat) -> String {
    t(match format {
        ImageFormat::Exr16 => "image-format-exr16",
        ImageFormat::Exr32 => "image-format-exr32",
        ImageFormat::Png8 => "image-format-png8",
        ImageFormat::Png16 => "image-format-png16",
        ImageFormat::Jpeg => "image-format-jpeg",
    })
}
