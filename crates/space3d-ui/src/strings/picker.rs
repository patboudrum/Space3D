//! Texts of the native file pickers (ADR-0160).

use space3d_i18n::t;

/// Type group of the project files in a native dialog.
pub fn pick_filter_projects() -> String {
    t("pick-filter-projects")
}

/// Type group of the model files (glTF, OBJ) in a native dialog.
pub fn pick_filter_models() -> String {
    t("pick-filter-models")
}

/// Type group of the picture files in a native dialog.
pub fn pick_filter_images() -> String {
    t("pick-filter-images")
}

/// Title of the "add an image" dialogs.
pub fn add_image_title() -> String {
    t("image-title")
}

/// Button of the path window that loads the picture.
pub fn button_load_image() -> String {
    t("button-load-image")
}

/// Button of the path dialogs that opens the system picker.
pub fn button_browse() -> String {
    t("button-browse")
}

/// Status bar hint while a system picker is open.
pub fn picker_open() -> String {
    t("picker-open")
}

/// Status bar notice when the system picker cannot be shown.
pub fn picker_unavailable() -> String {
    t("picker-unavailable")
}
