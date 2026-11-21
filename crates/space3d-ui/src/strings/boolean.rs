//! Texts of the boolean in progress (window, status bar).

use space3d_i18n::{t, t_args};

/// Title of the progress window.
pub fn title() -> String {
    t("boolean-run-title")
}

/// Message of the progress window.
pub fn progress(percent: u32) -> String {
    t_args("boolean-run-progress", &[("percent", &percent.to_string())])
}

/// Status bar: the user stopped the boolean, the scene is unchanged.
pub fn cancelled() -> String {
    t("boolean-run-cancelled")
}

/// Status bar: the result is on display, nothing is applied yet.
pub fn preview_ready() -> String {
    t("boolean-preview-ready")
}

/// Status bar: the preview was dropped because the objects changed.
pub fn preview_stale() -> String {
    t("boolean-preview-stale")
}

/// Status bar: a boolean of a modifier stack is being computed.
pub fn stack_progress(percent: u32) -> String {
    t_args(
        "boolean-stack-progress",
        &[("percent", &percent.to_string())],
    )
}

/// Status bar: a modifier of the stack could not be applied once computed.
pub fn stack_skipped(index: usize, reason: &str) -> String {
    t_args(
        "boolean-stack-skipped",
        &[("index", &index.to_string()), ("reason", reason)],
    )
}

/// Title of the window shown while a modifier stack is baked.
pub fn apply_title() -> String {
    t("apply-run-title")
}

/// Status bar: the user stopped the bake, the scene is unchanged.
pub fn apply_cancelled() -> String {
    t("apply-run-cancelled")
}

/// Title of the window shown while a project is read.
pub fn opening_title() -> String {
    t("open-run-title")
}

/// Message of that window.
pub fn opening_progress(name: &str) -> String {
    t_args("open-run-progress", &[("name", name)])
}

/// Status bar: the user stopped the opening, the project is unchanged.
pub fn opening_cancelled() -> String {
    t("open-run-cancelled")
}

/// Title of the window shown while a model file is read.
pub fn importing_title() -> String {
    t("import-run-title")
}

/// Message of that window.
pub fn importing_progress(name: &str) -> String {
    t_args("import-run-progress", &[("name", name)])
}

/// Status bar: the user stopped the import, the scene is unchanged.
pub fn importing_cancelled() -> String {
    t("import-run-cancelled")
}
