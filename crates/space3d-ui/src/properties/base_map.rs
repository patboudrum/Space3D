//! The "Image" row of the material editor: the picture the base colour is multiplied by, picked
//! from the scene's image library or loaded from a file.

use egui::{Align, ComboBox, Layout, Ui};
use space3d_core::{ImageId, MaterialId, Scene};

use super::PropertiesPanel;
use crate::outliner::EditRequest;
use crate::strings::{self, MatText};

/// Name of image `id` for a list; namesakes get their id appended to be told apart.
fn label_of(scene: &Scene, id: ImageId) -> String {
    let Some(image) = scene.image(id) else {
        return String::new();
    };
    let twins = scene.images().filter(|(_, o)| o.name == image.name).count();
    if twins > 1 {
        format!("{} #{}", image.name, id.raw())
    } else {
        image.name.clone()
    }
}

impl PropertiesPanel {
    /// The image fields of material `id`; `true` if the choice changed. Loading and deleting an
    /// image are sent as requests (they are not part of the material's draft).
    pub(super) fn base_map_section(
        &mut self,
        ui: &mut Ui,
        scene: &Scene,
        id: MaterialId,
        map: &mut Option<ImageId>,
        requests: &mut Vec<EditRequest>,
    ) -> bool {
        let before = *map;
        ui.horizontal(|ui| {
            let label = ui.label(strings::material(MatText::BaseMap));
            label.on_hover_text(strings::material(MatText::BaseMapHint));
            let selected = map.map_or_else(
                || strings::material(MatText::NoImage),
                |image| label_of(scene, image),
            );
            let combo = ComboBox::from_id_salt(("material-base-map", id.raw()))
                .width((ui.available_width() - 80.0).clamp(60.0, 160.0))
                .selected_text(selected)
                .show_ui(ui, |ui| {
                    let none =
                        ui.selectable_label(map.is_none(), strings::material(MatText::NoImage));
                    self.mark("base-map-none", &none);
                    if none.clicked() {
                        *map = None;
                    }
                    for (image, _) in scene.images() {
                        let item = ui.selectable_label(*map == Some(image), label_of(scene, image));
                        self.mark(&format!("base-map-{}", image.raw()), &item);
                        if item.clicked() {
                            *map = Some(image);
                        }
                    }
                });
            self.mark("material-base-map", &combo.response);
            let add = ui
                .button(strings::material(MatText::AddImage))
                .on_hover_text(strings::material(MatText::AddImageHint));
            self.mark("material-add-image", &add);
            if add.clicked() {
                requests.push(EditRequest::PickImage(id));
            }
        });
        if let Some(image) = *map {
            ui.horizontal(|ui| {
                let details = scene
                    .image(image)
                    .map_or_else(String::new, |i| strings::image_size(i.width(), i.height()));
                ui.label(
                    egui::RichText::new(details)
                        .small()
                        .color(crate::theme::text_dim()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let remove = ui
                        .button(strings::material(MatText::RemoveImage))
                        .on_hover_text(strings::material(MatText::RemoveImageHint));
                    self.mark("material-remove-image", &remove);
                    if remove.clicked() {
                        requests.push(EditRequest::RemoveImage(image));
                    }
                });
            });
        }
        *map != before
    }
}
