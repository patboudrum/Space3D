//! The Properties panel: the material of the selected mesh node (`materials.rs`), its modifier
//! stack (mirror, array), and the boolean section (`boolean.rs`).
//!
//! The panel only reads the scene. Discrete changes (add, remove, reorder, checkboxes, the axis)
//! are sent at once as one [`EditRequest::SetModifiers`]; a number being dragged or typed is kept
//! in a draft and sent when the drag ends or the field loses focus, so one edit is one undo step.

use egui::{
    Align, CollapsingHeader, ComboBox, DragValue, Frame, Layout, Margin, RichText, ScrollArea, Ui,
};
use glam::DVec3;
use space3d_core::{
    ArrayParams, Axis, MAX_ARRAY_COUNT, MirrorParams, Modifier, ModifierKind, Node, NodeId, Scene,
};

use crate::outliner::EditRequest;
use crate::strings::{self, PropText, WorldText};
use crate::theme;
use outcome::Outcome;

mod ao;
mod boolean;
mod emission;
mod fog;
mod generator;
mod greebles;
mod hull;
mod lens;
mod light;
mod materials;
mod outcome;
mod planet;
mod post;
mod shadows;
mod star;
mod volume;
mod world;

/// State of the panel between frames.
#[derive(Debug, Default)]
pub(crate) struct PropertiesPanel {
    /// Stack being edited by a drag or typing, not yet sent.
    draft: Option<(NodeId, Vec<Modifier>)>,
    /// Operation and second object picked in the boolean section.
    boolean: boolean::BooleanChoice,
    /// Recipe being edited by a drag or typing, not yet sent.
    gen_draft: Option<(NodeId, space3d_core::Recipe)>,
    /// What the Greebles section is set to.
    greebles: greebles::GreebleChoice,
    /// Material being edited by a drag or typing, not yet recorded.
    material_draft: Option<(space3d_core::MaterialId, space3d_core::Material)>,
    /// World being edited by a drag or typing, not yet recorded.
    world_draft: Option<space3d_core::WorldParams>,
    /// Planet being edited by a drag or typing, not yet recorded.
    planet_draft: Option<(NodeId, space3d_core::PlanetParams)>,
    /// Star being edited by a drag or typing, not yet recorded.
    star_draft: Option<(NodeId, space3d_core::StarParams)>,
    /// Light being edited by a drag or typing, not yet recorded.
    light_draft: Option<(NodeId, space3d_core::LightParams)>,
    /// Volume of haze being edited by a drag or typing, not yet recorded.
    volume_draft: Option<(NodeId, space3d_core::VolumeParams)>,
    /// Lens being edited by a drag or typing, not yet recorded.
    lens_draft: Option<space3d_core::LensParams>,
    /// Fog being edited by a drag or typing, not yet recorded.
    fog_draft: Option<space3d_core::FogParams>,
    /// Shadows being edited by a drag or typing, not yet recorded.
    shadow_draft: Option<space3d_core::ShadowParams>,
    /// Ambient occlusion being edited by a drag or typing, not yet recorded.
    ao_draft: Option<space3d_core::AoParams>,
    /// Post-processing being edited by a drag or typing, not yet recorded.
    post_draft: Option<space3d_core::PostParams>,
    /// Where the widgets of the last frame were (tests click on them).
    #[cfg(test)]
    pub(crate) marks: Vec<(String, egui::Rect)>,
}

impl PropertiesPanel {
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        scene: &Scene,
        (selection, faces): (Option<NodeId>, &[u32]),
        requests: &mut Vec<EditRequest>,
    ) {
        #[cfg(test)]
        self.marks.clear();
        let node = selection.and_then(|id| scene.node(id));
        let Some(node) = node else {
            self.draft = None;
            self.gen_draft = None;
            self.flush_material(scene, requests);
            ScrollArea::vertical().show(ui, |ui| {
                ui.label(
                    RichText::new(strings::panel_hint(crate::workspace::Panel::Properties))
                        .italics()
                        .color(theme::TEXT_DIM),
                );
                ui.add_space(8.0);
                self.lens(ui, scene, requests);
                ui.add_space(6.0);
                ui.separator();
                self.fog(ui, scene, requests);
                ui.add_space(6.0);
                ui.separator();
                self.shadows(ui, scene, requests);
                ui.add_space(6.0);
                ui.separator();
                self.ao(ui, scene, requests);
                ui.add_space(6.0);
                ui.separator();
                self.post(ui, scene, requests);
                ui.add_space(6.0);
                ui.separator();
                self.world(ui, scene, requests);
            });
            return;
        };
        if node.light.is_some() {
            // A light has no mesh: only its own settings apply.
            self.draft = None;
            self.gen_draft = None;
            self.flush_material(scene, requests);
            ScrollArea::vertical().show(ui, |ui| {
                ui.label(RichText::new(&node.name).strong().size(15.0));
                ui.add_space(6.0);
                self.light(ui, node, requests);
            });
            return;
        }
        self.light_draft = None;
        if node.volume.is_some() {
            // A volume has no mesh either: its medium is all there is to set.
            self.draft = None;
            self.gen_draft = None;
            self.flush_material(scene, requests);
            ScrollArea::vertical().show(ui, |ui| {
                ui.label(RichText::new(&node.name).strong().size(15.0));
                ui.add_space(6.0);
                self.volume(ui, node, requests);
            });
            return;
        }
        self.volume_draft = None;
        if node.base_shared_mesh().is_none() {
            self.draft = None;
            self.gen_draft = None;
            self.flush_material(scene, requests);
            ui.label(RichText::new(&node.name).strong());
            dim_centered(ui, strings::properties(PropText::NotAMesh));
            return;
        }
        if node.star.is_some() {
            // Same for a star: its shaders draw it.
            self.draft = None;
            self.gen_draft = None;
            self.planet_draft = None;
            self.flush_material(scene, requests);
            ScrollArea::vertical().show(ui, |ui| {
                ui.label(RichText::new(&node.name).strong().size(15.0));
                ui.add_space(6.0);
                self.star(ui, node, requests);
            });
            return;
        }
        self.star_draft = None;
        if node.planet.is_some() {
            // A planet is drawn by its shader: mesh tools (materials, modifiers...) do not apply.
            self.draft = None;
            self.gen_draft = None;
            self.flush_material(scene, requests);
            ScrollArea::vertical().show(ui, |ui| {
                ui.label(RichText::new(&node.name).strong().size(15.0));
                ui.add_space(6.0);
                self.planet(ui, node, requests);
            });
            return;
        }
        self.planet_draft = None;
        ScrollArea::vertical().show(ui, |ui| {
            ui.label(RichText::new(&node.name).strong().size(15.0));
            ui.add_space(6.0);
            if self.generator(ui, node, requests) {
                ui.add_space(6.0);
                ui.separator();
            }
            self.material(ui, scene, (node, faces), requests);
            ui.add_space(6.0);
            ui.separator();
            self.modifiers(ui, node, requests);
            ui.add_space(6.0);
            ui.separator();
            self.greebles(ui, node, faces, requests);
            ui.add_space(6.0);
            ui.separator();
            self.boolean(ui, scene, node, requests);
            ui.add_space(6.0);
            ui.separator();
            let camera = CollapsingHeader::new(
                RichText::new(strings::lens(crate::strings::LensText::Title)).strong(),
            )
            .id_salt("lens-section")
            .show(ui, |ui| self.lens(ui, scene, requests));
            self.mark("lens-header", &camera.header_response);
            ui.add_space(6.0);
            ui.separator();
            let fog = CollapsingHeader::new(
                RichText::new(strings::fog(crate::strings::FogText::Title)).strong(),
            )
            .id_salt("fog-section")
            .show(ui, |ui| self.fog(ui, scene, requests));
            self.mark("fog-header", &fog.header_response);
            ui.add_space(6.0);
            ui.separator();
            let shadows = CollapsingHeader::new(
                RichText::new(strings::shadows(crate::strings::ShadowText::Title)).strong(),
            )
            .id_salt("shadows-section")
            .show(ui, |ui| self.shadows(ui, scene, requests));
            self.mark("shadows-header", &shadows.header_response);
            ui.add_space(6.0);
            ui.separator();
            let ao = CollapsingHeader::new(
                RichText::new(strings::ao(crate::strings::AoText::Title)).strong(),
            )
            .id_salt("ao-section")
            .show(ui, |ui| self.ao(ui, scene, requests));
            self.mark("ao-header", &ao.header_response);
            ui.add_space(6.0);
            ui.separator();
            let post = CollapsingHeader::new(
                RichText::new(strings::post(crate::strings::PostText::Title)).strong(),
            )
            .id_salt("post-section")
            .show(ui, |ui| self.post(ui, scene, requests));
            self.mark("post-header", &post.header_response);
            ui.add_space(6.0);
            ui.separator();
            let header =
                CollapsingHeader::new(RichText::new(strings::world(WorldText::Title)).strong())
                    .id_salt("world-section")
                    .show(ui, |ui| self.world(ui, scene, requests));
            self.mark("world-header", &header.header_response);
        });
    }

    fn modifiers(&mut self, ui: &mut Ui, node: &Node, requests: &mut Vec<EditRequest>) {
        let mut stack = match &self.draft {
            Some((id, draft)) if *id == node.id => draft.clone(),
            _ => node.modifiers.clone(),
        };
        let skipped = node.evaluated.as_ref().map(|e| e.skipped.as_slice());
        let mut out = Outcome::default();

        ui.horizontal(|ui| {
            ui.label(RichText::new(strings::properties(PropText::Modifiers)).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let add = ui.menu_button(strings::properties(PropText::AddModifier), |ui| {
                    let kinds = [
                        ModifierKind::Mirror(MirrorParams::default()),
                        ModifierKind::Array(ArrayParams::default()),
                    ];
                    for kind in kinds {
                        let item = ui
                            .button(strings::modifier_name(&kind))
                            .on_hover_text(strings::modifier_hint(&kind));
                        self.mark(&format!("add-{}", strings::modifier_name(&kind)), &item);
                        if item.clicked() {
                            stack.push(Modifier::new(kind));
                            out.commit = true;
                            ui.close();
                        }
                    }
                });
                self.mark("add", &add.response);
                // Only what is recorded can be baked: not while a drag is pending.
                let bakeable = stack == node.modifiers && stack.iter().any(|m| m.enabled);
                let apply = ui
                    .add_enabled(
                        bakeable,
                        egui::Button::new(strings::properties(PropText::ApplyModifiers)),
                    )
                    .on_hover_text(strings::properties(PropText::ApplyModifiersHint));
                self.mark("apply", &apply);
                if apply.clicked() {
                    requests.push(EditRequest::ApplyModifiers { node: node.id });
                }
            });
        });
        ui.label(
            RichText::new(strings::properties(PropText::ModifiersHint))
                .small()
                .color(theme::TEXT_DIM),
        );
        ui.add_space(4.0);
        if stack.is_empty() {
            ui.label(
                RichText::new(strings::properties(PropText::NoModifiers))
                    .italics()
                    .color(theme::TEXT_DIM),
            );
        }

        let mut action: Option<(usize, Move)> = None;
        let last = stack.len().saturating_sub(1);
        for (index, modifier) in stack.iter_mut().enumerate() {
            let failed = skipped.is_some_and(|s| s.contains(&index));
            Frame::new()
                .fill(theme::BG_RAISED)
                .corner_radius(4)
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if let Some(step) = self.card(ui, index, last, modifier, failed, &mut out) {
                        action = Some((index, step));
                    }
                });
            ui.add_space(4.0);
        }
        if let Some((index, step)) = action {
            match step {
                Move::Up if index > 0 => stack.swap(index, index - 1),
                Move::Down if index < last => stack.swap(index, index + 1),
                Move::Remove => drop(stack.remove(index)),
                _ => {}
            }
            out.commit = true;
        }

        #[cfg(test)]
        self.marks.append(&mut out.marks);
        let pending = self.draft.as_ref().is_some_and(|(id, _)| *id == node.id);
        if out.commit || (out.released && (out.edited || pending)) {
            self.draft = None;
            if stack != node.modifiers {
                requests.push(EditRequest::SetModifiers {
                    node: node.id,
                    modifiers: stack,
                });
            } else if pending {
                // The drag came back to where it started: drop the live preview.
                requests.push(EditRequest::CancelPreview);
            }
        } else if out.edited || pending {
            if out.edited {
                // Show the drag live in the viewport; only the release records it.
                requests.push(EditRequest::PreviewModifiers {
                    node: node.id,
                    modifiers: stack.clone(),
                });
            }
            self.draft = Some((node.id, stack));
        }
    }

    /// One modifier: header (toggle, name, reorder / remove) and parameters.
    fn card(
        &mut self,
        ui: &mut Ui,
        index: usize,
        last: usize,
        modifier: &mut Modifier,
        failed: bool,
        out: &mut Outcome,
    ) -> Option<Move> {
        let mut step = None;
        ui.horizontal(|ui| {
            let toggle = ui
                .checkbox(&mut modifier.enabled, "")
                .on_hover_text(strings::properties(PropText::Enabled));
            self.mark(&format!("enabled-{index}"), &toggle);
            out.commit |= toggle.changed();
            ui.label(RichText::new(strings::modifier_name(&modifier.kind)).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut button = |ui: &mut Ui, label: &str, hint: PropText, enabled: bool, m| {
                    let r = ui
                        .add_enabled(enabled, icon_button(label))
                        .on_hover_text(strings::properties(hint));
                    self.mark(&format!("{m:?}-{index}"), &r);
                    if r.clicked() {
                        step = Some(m);
                    }
                };
                button(ui, "×", PropText::Remove, true, Move::Remove);
                button(ui, "v", PropText::MoveDown, index < last, Move::Down);
                button(ui, "^", PropText::MoveUp, index > 0, Move::Up);
            });
        });
        if failed && modifier.enabled {
            ui.label(
                RichText::new(strings::properties(PropText::Skipped))
                    .small()
                    .color(theme::ERROR),
            );
        }
        ui.add_enabled_ui(modifier.enabled, |ui| match &mut modifier.kind {
            ModifierKind::Mirror(p) => mirror_fields(ui, index, p, out),
            ModifierKind::Array(p) => array_fields(ui, index, p, out),
        });
        step
    }

    #[cfg(test)]
    fn mark(&mut self, name: &str, response: &egui::Response) {
        self.marks.push((name.to_owned(), response.rect));
    }

    #[cfg(not(test))]
    fn mark(&mut self, _name: &str, _response: &egui::Response) {}
}

/// A reorder / remove request from a card header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Move {
    Up,
    Down,
    Remove,
}

/// A small square button; the labels `^` and `v` are drawn as chevrons (the arrow glyphs are
/// not in egui's default fonts), anything else as text.
fn icon_button(label: &str) -> impl egui::Widget + '_ {
    move |ui: &mut Ui| {
        let size = egui::vec2(22.0, 18.0);
        if !matches!(label, "^" | "v") {
            return ui.add_sized(size, egui::Button::new(label));
        }
        let response = ui.add_sized(size, egui::Button::new(""));
        let visuals = ui.style().interact(&response);
        let c = response.rect.center();
        let dy = if label == "^" { -2.5 } else { 2.5 };
        let points = vec![
            egui::pos2(c.x - 4.0, c.y - dy),
            egui::pos2(c.x, c.y + dy),
            egui::pos2(c.x + 4.0, c.y - dy),
        ];
        ui.painter().add(egui::Shape::line(
            points,
            egui::Stroke::new(1.5, visuals.fg_stroke.color),
        ));
        response
    }
}

fn mirror_fields(ui: &mut Ui, index: usize, p: &mut MirrorParams, out: &mut Outcome) {
    ui.horizontal(|ui| {
        ui.label(strings::properties(PropText::Axis));
        let before = p.axis;
        ComboBox::from_id_salt(("mirror-axis", index))
            .width(48.0)
            .selected_text(axis_name(p.axis))
            .show_ui(ui, |ui| {
                for axis in Axis::ALL {
                    ui.selectable_value(&mut p.axis, axis, axis_name(axis));
                }
            });
        out.commit |= p.axis != before;
    });
    let merge = ui
        .checkbox(&mut p.merge, strings::properties(PropText::Merge))
        .on_hover_text(strings::properties(PropText::MergeHint));
    out.commit |= merge.changed();
    ui.add_enabled_ui(p.merge, |ui| {
        ui.horizontal(|ui| {
            ui.label(strings::properties(PropText::MergeDistance));
            let field = ui.add(
                DragValue::new(&mut p.merge_distance)
                    .speed(0.0005)
                    .fixed_decimals(4)
                    .range(0.0..=1000.0),
            );
            out.field(format!("distance-{index}"), &field);
        });
    });
}

fn array_fields(ui: &mut Ui, index: usize, p: &mut ArrayParams, out: &mut Outcome) {
    ui.horizontal(|ui| {
        ui.label(strings::properties(PropText::Count));
        let field = ui.add(DragValue::new(&mut p.count).range(1..=MAX_ARRAY_COUNT));
        out.field(format!("count-{index}"), &field);
    });
    offset_row(
        ui,
        ("relative", index),
        PropText::Relative,
        PropText::RelativeHint,
        &mut p.relative,
        out,
    );
    offset_row(
        ui,
        ("constant", index),
        PropText::Constant,
        PropText::ConstantHint,
        &mut p.constant,
        out,
    );
}

fn offset_row(
    ui: &mut Ui,
    (name, index): (&str, usize),
    label: PropText,
    hint: PropText,
    v: &mut DVec3,
    out: &mut Outcome,
) {
    ui.horizontal(|ui| {
        ui.label(strings::properties(label))
            .on_hover_text(strings::properties(hint));
        for (axis, value, color) in [
            ("x", &mut v.x, theme::AXIS_X),
            ("y", &mut v.y, theme::AXIS_Y),
            ("z", &mut v.z, theme::AXIS_Z),
        ] {
            let field = ui.add(
                DragValue::new(value)
                    .speed(0.01)
                    .fixed_decimals(2)
                    .range(-1000.0..=1000.0),
            );
            // A thin axis-coloured underline tells X / Y / Z apart without labels.
            let r = field.rect;
            ui.painter()
                .hline(r.x_range(), r.bottom(), egui::Stroke::new(1.5, color));
            out.field(format!("{name}-{axis}-{index}"), &field);
        }
    });
}

fn axis_name(axis: Axis) -> &'static str {
    match axis {
        Axis::X => "X",
        Axis::Y => "Y",
        Axis::Z => "Z",
    }
}

fn dim_centered(ui: &mut Ui, text: String) {
    ui.vertical_centered(|ui| {
        ui.add_space((ui.available_height() * 0.4).max(0.0));
        ui.label(RichText::new(text).color(theme::TEXT_DIM).italics());
    });
}

#[cfg(test)]
mod tests;
