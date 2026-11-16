//! Texts of the path-traced render panels (settings and preview).

use space3d_i18n::{t, t_args};

use crate::render_panel::RenderView;
use crate::render_settings::DenoiseMode;

/// A fixed text of the render panels in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderText {
    Size,
    Samples,
    SamplesHint,
    Denoise,
    DenoiseHint,
    ATrousSamples,
    ATrousSamplesHint,
    Start,
    Cancel,
    Empty,
    Idle,
    Raw,
    View,
    ViewHint,
}

/// The text for `text`.
pub fn render(text: RenderText) -> String {
    t(match text {
        RenderText::Size => "render-size",
        RenderText::Samples => "render-samples",
        RenderText::SamplesHint => "render-samples-hint",
        RenderText::Denoise => "render-denoise",
        RenderText::DenoiseHint => "render-denoise-hint",
        RenderText::ATrousSamples => "render-atrous-samples",
        RenderText::ATrousSamplesHint => "render-atrous-samples-hint",
        RenderText::Start => "render-start",
        RenderText::Cancel => "render-cancel",
        RenderText::Empty => "render-empty",
        RenderText::Idle => "render-idle",
        RenderText::Raw => "render-shown-raw",
        RenderText::View => "render-view",
        RenderText::ViewHint => "render-view-hint",
    })
}

/// Name of a denoising mode in the list.
pub fn denoise_mode(mode: DenoiseMode) -> String {
    t(match mode {
        DenoiseMode::Off => "render-denoise-off",
        DenoiseMode::Auto => "render-denoise-auto",
        DenoiseMode::Oidn => "render-denoise-oidn",
        DenoiseMode::ATrous => "render-denoise-atrous",
    })
}

/// Name of a preview view in the list.
pub fn render_view(view: RenderView) -> String {
    t(match view {
        RenderView::Image => "render-view-image",
        RenderView::Depth => "render-view-depth",
        RenderView::Normal => "render-view-normal",
        RenderView::Emission => "render-view-emission",
        RenderView::Id => "render-view-id",
        RenderView::Ao => "render-view-ao",
    })
}

/// Progress line: samples drawn out of the target.
pub fn render_progress(done: u32, total: u32, percent: u32) -> String {
    t_args(
        "render-progress",
        &[
            ("done", &done.to_string()),
            ("total", &total.to_string()),
            ("percent", &percent.to_string()),
        ],
    )
}

/// What filtered the picture on show, `device` being OIDN's.
pub fn render_shown(backend: &str, device: Option<&str>) -> String {
    t_args(
        "render-shown-denoised",
        &[("backend", backend), ("device", device.unwrap_or("-"))],
    )
}

/// Name of the built-in filter.
pub fn render_atrous_name() -> String {
    t("render-atrous-name")
}

/// Why the render could not run.
pub fn render_failed(err: &str) -> String {
    t_args("render-failed", &[("error", err)])
}
