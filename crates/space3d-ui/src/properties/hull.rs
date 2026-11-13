//! The "Procedural hull" block of the material editor: plates, panel lines, wear and dirt.

use egui::{CollapsingHeader, DragValue, Ui};
use space3d_core::{Hull, MAX_HULL_SEED, MAX_LINE_WIDTH, MaterialId, PLATE_SIZE_RANGE};

use super::PropertiesPanel;
use crate::strings::{self, MatText};

impl PropertiesPanel {
    /// The hull fields of material `id`; `true` if one changed. Open by default only when a layer
    /// is on, so a plain material stays compact.
    pub(super) fn hull_section(&mut self, ui: &mut Ui, id: MaterialId, hull: &mut Hull) -> bool {
        let mut edited = false;
        let header = CollapsingHeader::new(strings::material(MatText::Hull))
            .id_salt(("material-hull", id.raw()))
            .default_open(hull.is_active());
        let response = header.show(ui, |ui| {
            let fields = [
                (MatText::Plates, Some(MatText::PlatesHint), "plates"),
                (
                    MatText::Variation,
                    Some(MatText::VariationHint),
                    "variation",
                ),
                (MatText::Wear, Some(MatText::WearHint), "wear"),
                (MatText::Dirt, Some(MatText::DirtHint), "dirt"),
            ];
            for (label, hint, name) in fields {
                let value = match name {
                    "plates" => &mut hull.plates,
                    "variation" => &mut hull.variation,
                    "wear" => &mut hull.wear,
                    _ => &mut hull.dirt,
                };
                edited |= self.unit_field_hint(ui, (label, hint), &format!("hull-{name}"), value);
            }
            if hull.is_active() {
                edited |= self.hull_layout(ui, hull);
            }
        });
        response
            .header_response
            .on_hover_text(strings::material(MatText::HullHint));
        edited
    }

    /// Plate size, line width and seed: only meaningful once a layer is on.
    fn hull_layout(&mut self, ui: &mut Ui, hull: &mut Hull) -> bool {
        let mut edited = false;
        ui.horizontal(|ui| {
            ui.label(strings::material(MatText::PlateSize))
                .on_hover_text(strings::material(MatText::PlateSizeHint));
            let size = ui.add(
                DragValue::new(&mut hull.plate_size)
                    .speed(0.02)
                    .fixed_decimals(2)
                    .range(PLATE_SIZE_RANGE),
            );
            self.mark("material-hull-plate-size", &size);
            edited |= size.changed();
        });
        if hull.plates > 0.0 {
            ui.horizontal(|ui| {
                ui.label(strings::material(MatText::LineWidth));
                let width = ui.add(
                    DragValue::new(&mut hull.line_width)
                        .speed(0.001)
                        .fixed_decimals(3)
                        .range(0.0..=MAX_LINE_WIDTH),
                );
                self.mark("material-hull-line-width", &width);
                edited |= width.changed();
            });
        }
        ui.horizontal(|ui| {
            ui.label(strings::material(MatText::Seed));
            let seed = ui.add(
                DragValue::new(&mut hull.seed)
                    .speed(1)
                    .range(0..=MAX_HULL_SEED),
            );
            self.mark("material-hull-seed", &seed);
            edited |= seed.changed();
        });
        edited
    }
}
