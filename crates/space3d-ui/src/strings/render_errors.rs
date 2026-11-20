//! Texts of the failures of a path-traced render.
//!
//! `RenderFailure` and `DenoiseFailure` have English messages, for the log; this is where every
//! variant becomes a sentence in the selected language. The `match`es are exhaustive. What the
//! system or the OIDN library says stays as it wrote it, inside a translated sentence.

use space3d_i18n::{t, t_args};

use crate::render_failure::{DenoiseFailure, RenderFailure};

fn n(value: impl ToString) -> String {
    value.to_string()
}

fn denoise_failure(failure: &DenoiseFailure) -> String {
    match failure {
        DenoiseFailure::Size {
            width,
            height,
            pixels,
        } => t_args(
            "error-denoise-size",
            &[
                ("width", &n(width)),
                ("height", &n(height)),
                ("pixels", &n(pixels)),
            ],
        ),
        DenoiseFailure::OidnUnavailable(detail) => {
            t_args("error-denoise-unavailable", &[("detail", detail)])
        }
        DenoiseFailure::Oidn(detail) => t_args("error-denoise-oidn", &[("detail", detail)]),
    }
}

/// The reason a render could not run, in the selected language.
pub fn render_failure(failure: &RenderFailure) -> String {
    match failure {
        RenderFailure::NeedGpu => t("error-render-need-gpu"),
        RenderFailure::Size { width, height } => t_args(
            "error-render-size",
            &[("width", &n(width)), ("height", &n(height))],
        ),
        RenderFailure::TooLarge { triangles } => {
            t_args("error-render-too-large", &[("triangles", &n(triangles))])
        }
        RenderFailure::Readback => t("error-render-readback"),
        RenderFailure::Crashed => t("error-render-crashed"),
        RenderFailure::WorkerStart(detail) => {
            t_args("error-render-worker-start", &[("detail", detail)])
        }
        RenderFailure::BuilderStart(detail) => {
            t_args("error-render-builder-start", &[("detail", detail)])
        }
        RenderFailure::BuilderStopped => t("error-render-builder-stopped"),
        RenderFailure::PassesStopped => t("error-render-passes-stopped"),
        RenderFailure::Denoise(failure) => denoise_failure(failure),
    }
}

#[cfg(test)]
#[path = "render_errors_tests.rs"]
mod tests;
