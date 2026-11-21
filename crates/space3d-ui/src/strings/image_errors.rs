//! Texts of the failures of an image export and of the compositing.
//!
//! `ImageFailure`, `CompositeError`, `LutError`, `GraphError` and `ImageIoError` have English
//! messages, for the log; this is where every variant becomes a sentence in the selected
//! language. The `match`es are exhaustive. What a codec or a parser says about a file stays as
//! it wrote it, inside a translated sentence.

use space3d_compositor::{
    CompositeError, GraphError, LutError, MAX_LUT_FILE_BYTES, MAX_LUT_SIZE, MIN_LUT_SIZE, NodeId,
};
use space3d_i18n::{t, t_args};
use space3d_io::{ImageIoError, MAX_IMAGE_SIDE};

use super::file_errors::io_error;
use crate::shell::{ImageFailure, PassesProblem, TileFailure};

fn n(value: impl ToString) -> String {
    value.to_string()
}

fn side(width: u32, height: u32, max: u32) -> String {
    t_args(
        "error-image-side",
        &[
            ("width", &n(width)),
            ("height", &n(height)),
            ("max", &n(max)),
        ],
    )
}

pub(super) fn image_io_error(error: &ImageIoError) -> String {
    match error {
        ImageIoError::Size {
            width,
            height,
            expected,
            got,
        } => {
            if *width == 0 || *height == 0 || *width > MAX_IMAGE_SIDE || *height > MAX_IMAGE_SIDE {
                side(*width, *height, MAX_IMAGE_SIDE)
            } else {
                t_args(
                    "error-image-values",
                    &[
                        ("width", &n(width)),
                        ("height", &n(height)),
                        ("expected", &n(expected)),
                        ("got", &n(got)),
                    ],
                )
            }
        }
        ImageIoError::Io { path, source } => io_error(path, source),
        ImageIoError::Codec {
            format,
            path,
            message,
        } => t_args(
            "error-image-codec",
            &[
                ("format", format),
                ("path", &path.display().to_string()),
                ("detail", message),
            ],
        ),
    }
}

fn tile_failure(failure: &TileFailure) -> String {
    match failure {
        TileFailure::Size { width, height, max } => side(*width, *height, *max),
        TileFailure::Samples { got, max } => {
            t_args("error-tiles-samples", &[("got", &n(got)), ("max", &n(max))])
        }
        TileFailure::Limits(limit) => t_args("error-tiles-limits", &[("limit", &n(limit))]),
        TileFailure::Readback => t("error-tiles-readback"),
        TileFailure::Write(source) => t_args("error-tiles-write", &[("detail", &n(source))]),
    }
}

fn passes_problem(problem: PassesProblem) -> String {
    t(match problem {
        PassesProblem::NeedGpu => "error-passes-need-gpu",
        PassesProblem::DrawFailed => "error-passes-draw-failed",
        PassesProblem::Pending => "error-passes-pending",
    })
}

fn lut_error(error: &LutError) -> String {
    const MIB: u64 = 1024 * 1024;
    match error {
        LutError::Read(detail) => t_args("error-lut-read", &[("detail", detail)]),
        LutError::TooBig(size) => t_args(
            "error-lut-too-big",
            &[
                ("size", &n(size / MIB)),
                ("limit", &n(MAX_LUT_FILE_BYTES / MIB)),
            ],
        ),
        LutError::Line { line, reason } => {
            t_args("error-lut-line", &[("line", &n(line)), ("detail", reason)])
        }
        LutError::OneDimensional => t("error-lut-one-dimensional"),
        LutError::NoSize => t("error-lut-no-size"),
        LutError::BadSize(size) => t_args(
            "error-lut-bad-size",
            &[
                ("size", &n(size)),
                ("min", &n(MIN_LUT_SIZE)),
                ("max", &n(MAX_LUT_SIZE)),
            ],
        ),
        LutError::Count { expected, found } => t_args(
            "error-lut-count",
            &[("expected", &n(expected)), ("found", &n(found))],
        ),
        LutError::BadDomain => t("error-lut-domain"),
    }
}

fn composite_error(error: &CompositeError) -> String {
    let pixels = |[w, h]: &[u32; 2]| format!("{w} × {h}");
    match error {
        CompositeError::NoOutput => t("error-composite-no-output"),
        CompositeError::NoSource => t("error-composite-no-source"),
        CompositeError::MissingSource(name) => {
            t_args("error-composite-missing-source", &[("name", name)])
        }
        CompositeError::SizeMismatch(first, second) => t_args(
            "error-composite-size-mismatch",
            &[("first", &pixels(first)), ("second", &pixels(second))],
        ),
        CompositeError::BadImage(name, width, height) => t_args(
            "error-composite-bad-image",
            &[("name", name), ("width", &n(width)), ("height", &n(height))],
        ),
        CompositeError::Lut { path, reason } => t_args(
            "error-composite-lut",
            &[("path", path), ("reason", &lut_error(reason))],
        ),
        CompositeError::Readback => t("error-composite-readback"),
    }
}

/// The reason of a failed image export or compositing, in the selected language.
pub fn image_failure(failure: &ImageFailure) -> String {
    match failure {
        ImageFailure::Picture(error) => image_io_error(error),
        ImageFailure::Composite(error) => composite_error(error),
        ImageFailure::Tiles(error) => tile_failure(error),
        ImageFailure::Passes(problem) => passes_problem(*problem),
        ImageFailure::NoRender => t("error-image-no-render"),
        ImageFailure::NoPicture => t("error-image-no-picture"),
        ImageFailure::WorkerStart(source) => {
            t_args("error-composite-worker-start", &[("detail", &n(source))])
        }
        ImageFailure::WorkerStopped => t("error-composite-worker-stopped"),
    }
}

/// The reason a compositing graph was refused, in the selected language.
pub fn graph_error(error: &GraphError) -> String {
    let node = |id: &NodeId| n(id.0);
    match error {
        GraphError::NoNode(id) => t_args("error-graph-no-node", &[("node", &node(id))]),
        GraphError::NoInput(id, slot) => t_args(
            "error-graph-no-input",
            &[("node", &node(id)), ("slot", &n(slot))],
        ),
        GraphError::FromOutput(id) => t_args("error-graph-from-output", &[("node", &node(id))]),
        GraphError::Cycle { from, to } => t_args(
            "error-graph-cycle",
            &[("from", &node(from)), ("to", &node(to))],
        ),
        GraphError::Parse(detail) => t_args("error-graph-parse", &[("detail", detail)]),
        GraphError::Version(version) => t_args("error-graph-version", &[("version", &n(version))]),
    }
}

/// Status bar: the project's compositing graph could not be read.
pub fn graph_unreadable(error: &GraphError) -> String {
    t_args(
        "composite-graph-unreadable",
        &[("error", &graph_error(error))],
    )
}

#[cfg(test)]
#[path = "image_errors_tests.rs"]
mod tests;
