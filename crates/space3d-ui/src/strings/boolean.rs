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

/// Refusal: another boolean is still being computed.
pub fn busy() -> String {
    t("boolean-run-busy")
}
