//! The unit and vertical-axis fields of the import / export dialogs.

use egui::{ComboBox, DragValue, RichText};
use space3d_io::{ModelConvention, UNIT_RANGE, UpAxis};

use crate::{strings, theme};

/// Units one can pick instead of typing a factor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnitPreset {
    Metre,
    Centimetre,
    Millimetre,
    Inch,
    Foot,
}

impl UnitPreset {
    pub(crate) const ALL: [UnitPreset; 5] = [
        Self::Metre,
        Self::Centimetre,
        Self::Millimetre,
        Self::Inch,
        Self::Foot,
    ];

    /// Metres in one of this unit.
    pub(crate) fn metres(self) -> f64 {
        match self {
            Self::Metre => 1.0,
            Self::Centimetre => 0.01,
            Self::Millimetre => 0.001,
            Self::Inch => 0.0254,
            Self::Foot => 0.3048,
        }
    }

    /// The preset a factor stands for, if it is one of them.
    pub(crate) fn of(unit: f64) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|p| (p.metres() - unit).abs() <= p.metres() * 1e-9)
    }
}

/// Draws the unit and up-axis fields. `import` only changes the wording of the hint.
pub(super) fn convention_fields(ui: &mut egui::Ui, convention: &mut ModelConvention, import: bool) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(strings::model_unit_label());
        let current = UnitPreset::of(convention.unit);
        ComboBox::from_id_salt("model-unit")
            .selected_text(strings::model_unit_name(current))
            .show_ui(ui, |ui| {
                for preset in UnitPreset::ALL {
                    if ui
                        .selectable_label(
                            current == Some(preset),
                            strings::model_unit_name(Some(preset)),
                        )
                        .clicked()
                    {
                        convention.unit = preset.metres();
                    }
                }
            });
        ui.add(
            DragValue::new(&mut convention.unit)
                .range(UNIT_RANGE.0..=UNIT_RANGE.1)
                .speed(0.001)
                .max_decimals(6)
                .prefix(strings::model_unit_prefix())
                .suffix(strings::model_unit_suffix()),
        );
    });
    ui.horizontal(|ui| {
        ui.label(strings::model_up_label());
        for (axis, name) in [
            (UpAxis::Y, strings::model_up_y()),
            (UpAxis::Z, strings::model_up_z()),
        ] {
            ui.selectable_value(&mut convention.up, axis, name);
        }
    });
    ui.label(RichText::new(strings::model_convention_hint(import)).color(theme::text_dim()));
}
