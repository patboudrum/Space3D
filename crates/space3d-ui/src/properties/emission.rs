//! The "Emission map" block of the material editor: which parts of the surface glow.

use std::ops::RangeInclusive;

use egui::{CollapsingHeader, ComboBox, DragValue, Ui};
use space3d_core::{
    ASPECT_RANGE, CELL_SIZE_RANGE, EmissionMap, EmissionPattern, FILL_RANGE, MAX_EMISSION_SEED,
    MaterialId,
};

use super::PropertiesPanel;
use crate::strings::{self, MatText};

impl PropertiesPanel {
    /// The emission-map fields of material `id`; `true` if one changed. Open by default only when
    /// a pattern is chosen, so a plain material stays compact.
    pub(super) fn emission_map_section(
        &mut self,
        ui: &mut Ui,
        id: MaterialId,
        map: &mut EmissionMap,
    ) -> bool {
        let mut edited = false;
        let header = CollapsingHeader::new(strings::material(MatText::EmissionMap))
            .id_salt(("material-emission-map", id.raw()))
            .default_open(map.is_active());
        let response = header.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(strings::material(MatText::EmissionPattern));
                let before = map.pattern;
                let combo = ComboBox::from_id_salt(("emission-pattern", id.raw()))
                    .selected_text(strings::emission_pattern(map.pattern))
                    .show_ui(ui, |ui| {
                        for p in EmissionPattern::ALL {
                            let text = strings::emission_pattern(p);
                            ui.selectable_value(&mut map.pattern, p, text);
                        }
                    });
                self.mark("material-emap-pattern", &combo.response);
                edited |= map.pattern != before;
            });
            if map.is_active() {
                edited |= self.emission_map_fields(ui, map);
            }
        });
        response
            .header_response
            .on_hover_text(strings::material(MatText::EmissionMapHint));
        edited
    }

    /// Cell size, window shape, lit share, variation and seed.
    fn emission_map_fields(&mut self, ui: &mut Ui, map: &mut EmissionMap) -> bool {
        let windows = map.pattern == EmissionPattern::Windows;
        let mut edited = false;
        let number = |panel: &mut Self, ui: &mut Ui, label, hint, name: &str, value, range| {
            ui.horizontal(|ui| {
                let text = ui.label(strings::material(label));
                if let Some(hint) = hint {
                    text.on_hover_text(strings::material(hint));
                }
                let field = ui.add(
                    DragValue::new(value)
                        .speed(0.01)
                        .fixed_decimals(2)
                        .range(range),
                );
                panel.mark(&format!("material-emap-{name}"), &field);
                field.changed()
            })
            .inner
        };
        let size = (MatText::CellSize, Some(MatText::CellSizeHint), "cell-size");
        edited |= number(
            self,
            ui,
            size.0,
            size.1,
            size.2,
            &mut map.cell_size,
            CELL_SIZE_RANGE,
        );
        if windows {
            let aspect = (MatText::Aspect, Some(MatText::AspectHint), "aspect");
            edited |= number(
                self,
                ui,
                aspect.0,
                aspect.1,
                aspect.2,
                &mut map.aspect,
                ASPECT_RANGE,
            );
        }
        let fill = (MatText::Fill, Some(MatText::FillHint), "fill");
        edited |= number(self, ui, fill.0, fill.1, fill.2, &mut map.fill, FILL_RANGE);
        let unit: RangeInclusive<f32> = 0.0..=1.0;
        let lit = (MatText::Lit, Some(MatText::LitHint), "lit");
        edited |= number(self, ui, lit.0, lit.1, lit.2, &mut map.lit, unit.clone());
        let var = (
            MatText::Variation,
            Some(MatText::EmapVariationHint),
            "variation",
        );
        edited |= number(self, ui, var.0, var.1, var.2, &mut map.variation, unit);
        ui.horizontal(|ui| {
            ui.label(strings::material(MatText::Seed));
            let seed = ui.add(
                DragValue::new(&mut map.seed)
                    .speed(1)
                    .range(0..=MAX_EMISSION_SEED),
            );
            self.mark("material-emap-seed", &seed);
            edited |= seed.changed();
        });
        edited
    }
}
