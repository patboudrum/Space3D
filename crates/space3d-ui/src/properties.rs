//! The Properties panel: the material of the selected mesh node (`materials.rs`), its modifier
//! stack (mirror, array), and the boolean section (`boolean.rs`).
//!
//! The panel only reads the scene. Discrete changes (add, remove, reorder, checkboxes, the axis)
//! are sent at once as one [`EditRequest::SetModifiers`]; a number being dragged or typed is kept
//! in a draft and sent when the drag ends or the field loses focus, so one edit is one undo step.

use egui::{CollapsingHeader, RichText, ScrollArea, Ui};
use space3d_core::{Axis, Modifier, NodeId, Scene};

use crate::outliner::EditRequest;
use crate::strings::{self, PropText, WorldText};
use crate::theme;
use outcome::Outcome;

mod ao;
mod array;
mod base_map;
mod boolean;
mod boolean_modifier;
mod emission;
mod fog;
mod generator;
mod greebles;
mod hull;
mod lens;
mod light;
mod material_editor;
mod materials;
mod mirror;
mod mirror_link;
mod modifier_stack;
mod outcome;
mod planet;
mod post;
mod preset_thumbs;
mod reorder;
mod shadows;
mod star;
mod volume;
mod world;

/// State of the panel between frames.
#[derive(Debug, Default)]
pub(crate) struct PropertiesPanel {
    /// Stack being edited by a drag or typing, not yet sent.
    draft: Option<(NodeId, Vec<Modifier>)>,
    /// Modifier card being dragged to another place in the stack.
    reorder: Option<reorder::Grab>,
    /// Operation and other objects picked in the boolean section.
    boolean: boolean::BooleanChoice,
    /// The boolean whose result the viewport shows, as the shell reports it.
    boolean_preview: Option<boolean::PreviewKey>,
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
    /// Thumbnails of the material presets (see `preset_thumbs`).
    preset_thumbs: preset_thumbs::PresetThumbs,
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
                        .color(theme::text_dim()),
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
                ui.label(RichText::new(&node.name).strong().size(theme::scaled(15.0)));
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
                ui.label(RichText::new(&node.name).strong().size(theme::scaled(15.0)));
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
                ui.label(RichText::new(&node.name).strong().size(theme::scaled(15.0)));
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
                ui.label(RichText::new(&node.name).strong().size(theme::scaled(15.0)));
                ui.add_space(6.0);
                self.planet(ui, node, requests);
            });
            return;
        }
        self.planet_draft = None;
        ScrollArea::vertical().show(ui, |ui| {
            ui.label(RichText::new(&node.name).strong().size(theme::scaled(15.0)));
            ui.add_space(6.0);
            if self.generator(ui, node, requests) {
                ui.add_space(6.0);
                ui.separator();
            }
            self.material(ui, scene, (node, faces), requests);
            ui.add_space(6.0);
            ui.separator();
            self.modifiers(ui, scene, node, requests);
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

    #[cfg(test)]
    fn mark(&mut self, name: &str, response: &egui::Response) {
        self.marks.push((name.to_owned(), response.rect));
    }

    #[cfg(not(test))]
    fn mark(&mut self, _name: &str, _response: &egui::Response) {}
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
        ui.label(RichText::new(text).color(theme::text_dim()).italics());
    });
}

#[cfg(test)]
mod tests;
