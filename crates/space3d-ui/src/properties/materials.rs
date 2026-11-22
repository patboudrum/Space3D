//! The "Material" section of the Properties panel: assign a material to the object or to the
//! selected face, create / delete materials, and edit the parameters of the one shown.
//!
//! Assigning, creating and deleting are sent at once. Editing a parameter works on a draft that is
//! shown live in the viewport (`EditRequest::PreviewMaterial`) and recorded as one undo step
//! (`EditRequest::SetMaterial`) as soon as no mouse button is held and no text field has focus, so
//! a colour drag or a typed name is one edit however long it lasts.

use egui::{Align, ComboBox, DragValue, Frame, Layout, Margin, RichText, TextEdit, Ui};
use space3d_core::{
    MAX_EMISSION_STRENGTH, MAX_MATERIAL_NAME, Material, MaterialId, MaterialTarget, Node,
    PresetCategory, Scene, UV_SCALE_RANGE, presets_in,
};

use super::PropertiesPanel;
use crate::outliner::EditRequest;
use crate::strings::{self, MatText};
use crate::theme;

/// Gamma-encoded value of a linear channel (what a colour picker shows).
fn srgb_from_linear(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Linear value of a gamma-encoded channel.
fn linear_from_srgb(c: f32) -> f32 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// A colour picker over a linear colour; `true` if the user changed it. The stored value is only
/// touched on a change, so merely drawing the picker never drifts it.
pub(super) fn color_picker(ui: &mut Ui, linear: &mut [f32; 3]) -> (bool, egui::Response) {
    let mut shown = linear.map(srgb_from_linear);
    let response = ui.color_edit_button_rgb(&mut shown);
    let changed = response.changed();
    if changed {
        *linear = shown.map(|c| linear_from_srgb(c).clamp(0.0, 1.0));
    }
    (changed, response)
}

/// Name of material `id` for a list; namesakes get their id appended to be told apart.
fn label_of(scene: &Scene, id: MaterialId) -> String {
    let Some(material) = scene.material(id) else {
        return String::new();
    };
    let twins = scene
        .materials()
        .filter(|(_, other)| other.name == material.name)
        .count();
    if twins > 1 {
        format!("{} #{}", material.name, id.raw())
    } else {
        material.name.clone()
    }
}

/// What the faces of one slot have in common.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SlotChoice {
    /// Every target resolves to the same material (`None`: none at all).
    Same(Option<MaterialId>),
    /// The targets differ: no single material to show.
    Mixed,
}

/// The material shared by `targets`, or [`SlotChoice::Mixed`] when they differ.
pub(super) fn slot_choice(scene: &Scene, targets: &[MaterialTarget]) -> SlotChoice {
    let mut materials = targets.iter().map(|&t| scene.material_in_slot(t));
    let first = materials.next().flatten();
    if materials.all(|m| m == first) {
        SlotChoice::Same(first)
    } else {
        SlotChoice::Mixed
    }
}

impl PropertiesPanel {
    /// Records the edit in progress (if any) so it is not lost when the panel stops showing it.
    pub(super) fn flush_material(&mut self, scene: &Scene, requests: &mut Vec<EditRequest>) {
        if let Some((id, material)) = self.material_draft.take()
            && scene.material(id).is_some_and(|stored| *stored != material)
        {
            requests.push(EditRequest::SetMaterial { id, material });
        }
    }

    pub(super) fn material(
        &mut self,
        ui: &mut Ui,
        scene: &Scene,
        (node, faces): (&Node, &[u32]),
        requests: &mut Vec<EditRequest>,
    ) {
        let object = MaterialTarget::object(node.id);
        // Faces of the selection that exist; the last one is the active face.
        let face_targets: Vec<MaterialTarget> = faces
            .iter()
            .filter(|&&f| {
                node.base_mesh()
                    .is_some_and(|m| (f as usize) < m.face_count())
            })
            .map(|&f| MaterialTarget::face(node.id, f))
            .collect();
        let face_target = face_targets.last().copied();

        ui.horizontal(|ui| {
            ui.label(RichText::new(strings::material(MatText::Title)).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // New materials and presets go to every selected face, or to the object.
                let targets = if face_targets.is_empty() {
                    vec![object]
                } else {
                    face_targets.clone()
                };
                let new = ui
                    .button(strings::material(MatText::New))
                    .on_hover_text(strings::material(MatText::NewHint));
                self.mark("material-new", &new);
                if new.clicked() {
                    requests.push(EditRequest::AddMaterial(targets.clone()));
                }
                self.presets_menu(ui, &targets, requests);
            });
        });
        self.slot(
            ui,
            scene,
            (&[object], strings::material(MatText::Object)),
            strings::material(MatText::None),
            requests,
        );
        if let Some(active) = face_target {
            let name = match face_targets.len() {
                1 => strings::face_slot(active.face.unwrap_or_default()),
                count => strings::face_slots(count),
            };
            let inherit = strings::material(MatText::Inherit);
            self.slot(ui, scene, (&face_targets, name), inherit, requests);
        }

        // The material the slots resolve to for the selected face (or the object) is the one edited.
        let shown = face_target
            .and_then(|t| scene.material_in_slot(t))
            .or(node.material)
            .and_then(|id| scene.material(id).map(|m| (id, m)));
        if self.material_draft.as_ref().map(|(id, _)| *id) != shown.map(|(id, _)| id) {
            self.flush_material(scene, requests);
        }
        match shown {
            Some((id, stored)) => self.editor(ui, scene, (id, stored), requests),
            None => {
                ui.label(
                    RichText::new(strings::material(MatText::Empty))
                        .italics()
                        .color(theme::text_dim()),
                );
            }
        }
    }

    /// The "Presets" menu: one submenu per category; picking a look creates a material from it
    /// and assigns it to `target`.
    fn presets_menu(
        &mut self,
        ui: &mut Ui,
        targets: &[MaterialTarget],
        requests: &mut Vec<EditRequest>,
    ) {
        let menu = ui.menu_button(strings::material(MatText::Presets), |ui| {
            for category in PresetCategory::ALL {
                ui.menu_button(strings::preset_category(category), |ui| {
                    for preset in presets_in(category) {
                        let item = ui.button(strings::preset_name(preset.id));
                        self.mark(&format!("preset-{}", preset.id), &item);
                        if item.clicked() {
                            requests.push(EditRequest::AddPreset {
                                preset: preset.id,
                                targets: targets.to_vec(),
                            });
                            ui.close();
                        }
                    }
                });
            }
        });
        let response = menu
            .response
            .on_hover_text(strings::material(MatText::PresetsHint));
        self.mark("material-presets", &response);
    }

    /// One slot (the object's, or the faces selected together): a list of the library with the
    /// current choice. With several targets a pick goes to all of them; when they do not share
    /// one material the list reads "mixed" and highlights nothing.
    fn slot(
        &mut self,
        ui: &mut Ui,
        scene: &Scene,
        (targets, label): (&[MaterialTarget], String),
        none: String,
        requests: &mut Vec<EditRequest>,
    ) {
        let Some(&target) = targets.last() else {
            return;
        };
        let choice = slot_choice(scene, targets);
        let current = match choice {
            SlotChoice::Same(id) => id,
            SlotChoice::Mixed => None,
        };
        let mixed = choice == SlotChoice::Mixed;
        let name = if target.face.is_some() {
            "face"
        } else {
            "object"
        };
        ui.horizontal(|ui| {
            ui.label(label);
            let selected = if mixed {
                strings::material(MatText::Mixed)
            } else {
                current.map_or_else(|| none.clone(), |id| label_of(scene, id))
            };
            let combo = ComboBox::from_id_salt(("material-slot", target.node.raw(), target.face))
                .width(ui.available_width().min(180.0))
                .selected_text(selected)
                .show_ui(ui, |ui| {
                    let mut picked = None;
                    let unset = ui.selectable_label(choice == SlotChoice::Same(None), &none);
                    self.mark(&format!("slot-{name}-none"), &unset);
                    if unset.clicked() {
                        picked = Some(None);
                    }
                    for (id, _) in scene.materials() {
                        let item = ui.selectable_label(
                            choice == SlotChoice::Same(Some(id)),
                            label_of(scene, id),
                        );
                        self.mark(&format!("slot-{name}-{}", id.raw()), &item);
                        if item.clicked() {
                            picked = Some(Some(id));
                        }
                    }
                    picked
                });
            self.mark(&format!("slot-{name}"), &combo.response);
            if let Some(Some(material)) = combo.inner
                && (material != current || targets.len() > 1)
            {
                requests.push(EditRequest::AssignMaterial {
                    targets: targets.to_vec(),
                    material,
                });
            }
        });
    }

    /// Parameters of material `id`, edited through a draft (see the module documentation).
    fn editor(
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
            .fill(theme::BG_RAISED)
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

    /// A 0..1 number field; `true` if it changed.
    pub(super) fn unit_field(
        &mut self,
        ui: &mut Ui,
        label: MatText,
        name: &str,
        value: &mut f32,
    ) -> bool {
        self.unit_field_hint(ui, (label, None), name, value)
    }

    /// A 0..1 number field with an optional hover text; `true` if it changed.
    pub(super) fn unit_field_hint(
        &mut self,
        ui: &mut Ui,
        (label, hint): (MatText, Option<MatText>),
        name: &str,
        value: &mut f32,
    ) -> bool {
        ui.horizontal(|ui| {
            let text = ui.label(strings::material(label));
            if let Some(hint) = hint {
                text.on_hover_text(strings::material(hint));
            }
            let field = ui.add(
                DragValue::new(value)
                    .speed(0.005)
                    .fixed_decimals(2)
                    .range(0.0..=1.0),
            );
            self.mark(&format!("material-{name}"), &field);
            field.changed()
        })
        .inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colour_encoding_round_trips() {
        for i in 0..=100 {
            let c = i as f32 / 100.0;
            assert!(
                (linear_from_srgb(srgb_from_linear(c)) - c).abs() < 1e-5,
                "{c}"
            );
        }
        assert!(
            srgb_from_linear(0.5) > 0.7,
            "mid linear grey is bright in sRGB"
        );
    }
}
