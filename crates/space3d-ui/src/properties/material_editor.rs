//! The parameter editor of the Material section: colour, light, wear, textures of the shown
//! material, edited through a draft (see `materials`).

use egui::{Align, DragValue, Frame, Layout, Margin, RichText, TextEdit, Ui};
use space3d_core::{
    MAX_EMISSION_STRENGTH, MAX_MATERIAL_NAME, Material, MaterialId, Scene, UV_SCALE_RANGE,
};

use super::PropertiesPanel;
use super::materials::color_picker;
use crate::outliner::EditRequest;
use crate::strings::{self, MatText};
use crate::theme;

impl PropertiesPanel {
    /// Parameters of material `id`, edited through a draft (see the module documentation).
    pub(super) fn editor(
        &mut self,
        ui: &mut Ui,
        scene: &Scene,
        (id, stored): (MaterialId, &Material),
        requests: &mut Vec<EditRequest>,
    ) {
        let mut m = match &self.material_draft {
            Some((draft, material)) if *draft == id => material.clone(),
            _ => stored.clone(),
        };
        let mut edited = false;
        let uses = scene.material_uses(id).len();
        let mut delete = false;
        Frame::new()
            .fill(theme::bg_raised())
            .corner_radius(4)
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(strings::material(MatText::Name));
                    let name = ui.add(
                        TextEdit::singleline(&mut m.name)
                            .char_limit(MAX_MATERIAL_NAME)
                            .desired_width(ui.available_width()),
                    );
                    self.mark("material-name", &name);
                    edited |= name.changed();
                });
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(strings::uses(uses))
                            .small()
                            .color(theme::text_dim()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let remove = ui
                            .button(strings::material(MatText::Delete))
                            .on_hover_text(strings::material(MatText::DeleteHint));
                        self.mark("material-delete", &remove);
                        delete = remove.clicked();
                    });
                });
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(strings::material(MatText::Color));
                    let (changed, response) = color_picker(ui, &mut m.base_color);
                    self.mark("material-color", &response);
                    edited |= changed;
                });
                edited |= self.unit_field(ui, MatText::Metallic, "metallic", &mut m.metallic);
                edited |= self.unit_field(ui, MatText::Roughness, "roughness", &mut m.roughness);
                let (label, hint) = (MatText::Specular, Some(MatText::SpecularHint));
                edited |= self.unit_field_hint(ui, (label, hint), "specular", &mut m.specular);
                let (label, hint) = (MatText::Clearcoat, Some(MatText::ClearcoatHint));
                edited |= self.unit_field_hint(ui, (label, hint), "clearcoat", &mut m.clearcoat);
                if m.clearcoat > 0.0 {
                    let rough = &mut m.clearcoat_roughness;
                    edited |= self.unit_field(ui, MatText::CoatRoughness, "coat-roughness", rough);
                }
                edited |= self.base_map_section(ui, scene, id, &mut m.base_map, requests);
                edited |= self.hull_section(ui, id, &mut m.hull);
                ui.horizontal(|ui| {
                    ui.label(strings::material(MatText::Emission));
                    let (changed, response) = color_picker(ui, &mut m.emission);
                    self.mark("material-emission", &response);
                    edited |= changed;
                    ui.label(strings::material(MatText::Strength));
                    let strength = ui.add(
                        DragValue::new(&mut m.emission_strength)
                            .speed(0.05)
                            .fixed_decimals(2)
                            .range(0.0..=MAX_EMISSION_STRENGTH),
                    );
                    self.mark("material-strength", &strength);
                    edited |= strength.changed();
                });
                edited |= self.emission_map_section(ui, id, &mut m.emission_map);
                ui.horizontal(|ui| {
                    let checker = ui
                        .checkbox(&mut m.checker, strings::material(MatText::Checker))
                        .on_hover_text(strings::material(MatText::CheckerHint));
                    self.mark("material-checker", &checker);
                    edited |= checker.changed();
                    ui.add_enabled_ui(m.checker || m.base_map.is_some(), |ui| {
                        ui.label(strings::material(MatText::UvScale));
                        let scale = ui.add(
                            DragValue::new(&mut m.uv_scale)
                                .speed(0.02)
                                .fixed_decimals(2)
                                .range(UV_SCALE_RANGE),
                        );
                        self.mark("material-uv-scale", &scale);
                        edited |= scale.changed();
                    });
                });
            });
        ui.add_space(4.0);

        if delete {
            self.material_draft = None;
            requests.push(EditRequest::RemoveMaterial(id));
            return;
        }
        let pending = self.material_draft.is_some();
        if edited || pending {
            // Held mouse button or focused text field: the edit goes on, keep showing it live.
            let busy = ui.input(|i| i.pointer.any_down()) || ui.ctx().egui_wants_keyboard_input();
            if busy {
                self.material_draft = Some((id, m.clone()));
                requests.push(EditRequest::PreviewMaterial { id, material: m });
            } else {
                self.material_draft = None;
                if m != *stored {
                    requests.push(EditRequest::SetMaterial { id, material: m });
                }
            }
        }
    }
}
