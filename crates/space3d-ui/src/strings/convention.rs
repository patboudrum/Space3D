//! Texts of the unit and vertical-axis fields of the import / export dialogs.

use space3d_i18n::t;

use crate::shell::UnitPreset;

/// Label before the unit picker.
pub fn model_unit_label() -> String {
    t("model-unit-label")
}

/// Name of a preset unit; `None` is a factor typed by hand.
pub fn model_unit_name(preset: Option<UnitPreset>) -> String {
    t(match preset {
        Some(UnitPreset::Metre) => "model-unit-metre",
        Some(UnitPreset::Centimetre) => "model-unit-centimetre",
        Some(UnitPreset::Millimetre) => "model-unit-millimetre",
        Some(UnitPreset::Inch) => "model-unit-inch",
        Some(UnitPreset::Foot) => "model-unit-foot",
        None => "model-unit-custom",
    })
}

/// Before the factor field: "1 unit = " (Fluent trims the spaces of a value, so they are added
/// here).
pub fn model_unit_prefix() -> String {
    format!("{} ", t("model-unit-prefix"))
}

/// After the factor field: " m".
pub fn model_unit_suffix() -> String {
    format!(" {}", t("model-unit-suffix"))
}

/// Label before the vertical-axis choice.
pub fn model_up_label() -> String {
    t("model-up-label")
}

/// The Y-up choice.
pub fn model_up_y() -> String {
    t("model-up-y")
}

/// The Z-up choice.
pub fn model_up_z() -> String {
    t("model-up-z")
}

/// What the two fields do, for an import or an export.
pub fn model_convention_hint(import: bool) -> String {
    t(if import {
        "model-convention-hint-import"
    } else {
        "model-convention-hint-export"
    })
}

#[cfg(test)]
#[path = "convention_tests.rs"]
mod tests;
