//! The Outliner panel: the scene hierarchy with selection, rename and add / delete actions.
//!
//! The panel only reads the scene; what the user asks for is returned as [`EditRequest`]s and
//! applied by the shell through undo-able commands.

use egui::{Key, RichText, Sense, TextEdit, Ui, collapsing_header::CollapsingState};
use space3d_core::{NodeId, NodeKind, PrimitiveKind, Scene};

use crate::{strings, theme};

mod request;
pub(crate) use request::EditRequest;

/// State of the outliner between frames.
#[derive(Debug, Default)]
pub(crate) struct OutlinerPanel {
    /// Node being renamed and the text typed so far.
    renaming: Option<(NodeId, String)>,
}

impl OutlinerPanel {
    /// Draws the panel and appends the user's requests to `out`.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        scene: &Scene,
        selected: Option<NodeId>,
        out: &mut Vec<EditRequest>,
    ) {
        ui.horizontal_wrapped(|ui| {
            ui.menu_button(strings::menu_add(), |ui| add_menu(ui, selected, out))
                .response
                .on_hover_text(strings::welcome(strings::WelcomeText::AddMenuHint));
            let hint = strings::button_hint(strings::ButtonHint::Delete);
            let delete = ui
                .add_enabled(selected.is_some(), egui::Button::new(strings::delete()))
                .on_hover_text(&hint)
                .on_disabled_hover_text(&hint);
            if delete.clicked()
                && let Some(id) = selected
            {
                out.push(EditRequest::Remove(id));
            }
        });
        ui.separator();

        if scene.is_empty() {
            ui.label(
                RichText::new(strings::empty_scene())
                    .color(theme::text_dim())
                    .italics(),
            );
            return;
        }
        if self
            .renaming
            .as_ref()
            .is_some_and(|(id, _)| !scene.contains(*id))
        {
            self.renaming = None; // the node vanished (undo / delete) while being renamed
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for &root in scene.children(None) {
                    self.node_row(ui, scene, root, selected, out);
                }
            });
    }

    fn node_row(
        &mut self,
        ui: &mut Ui,
        scene: &Scene,
        id: NodeId,
        selected: Option<NodeId>,
        out: &mut Vec<EditRequest>,
    ) {
        let Some(node) = scene.node(id) else { return };
        if node.children.is_empty() {
            ui.horizontal(|ui| {
                ui.add_space(ui.spacing().indent);
                self.row_label(ui, scene, id, selected, out);
            });
            return;
        }
        let state_id = ui.make_persistent_id(("outliner", id));
        CollapsingState::load_with_default_open(ui.ctx(), state_id, true)
            .show_header(ui, |ui| self.row_label(ui, scene, id, selected, out))
            .body(|ui| {
                for &child in &node.children {
                    self.node_row(ui, scene, child, selected, out);
                }
            });
    }

    /// Name of a node: selectable label, or a text field while renaming; plus its context menu.
    fn row_label(
        &mut self,
        ui: &mut Ui,
        scene: &Scene,
        id: NodeId,
        selected: Option<NodeId>,
        out: &mut Vec<EditRequest>,
    ) {
        let Some(node) = scene.node(id) else { return };
        if let Some((rename_id, text)) = &mut self.renaming
            && *rename_id == id
        {
            let edit = ui.add(TextEdit::singleline(text).desired_width(140.0));
            if !edit.has_focus() && !edit.lost_focus() {
                edit.request_focus();
            }
            if edit.lost_focus() {
                let cancelled = ui.input(|i| i.key_pressed(Key::Escape));
                if !cancelled && !text.trim().is_empty() && *text != node.name {
                    out.push(EditRequest::Rename(id, text.trim().to_owned()));
                }
                self.renaming = None;
            }
            return;
        }

        let response = ui
            .add(egui::Button::selectable(
                selected == Some(id),
                RichText::new(&node.name),
            ))
            .interact(Sense::click());
        if response.clicked() {
            out.push(EditRequest::Select(Some(id)));
        }
        if response.double_clicked() {
            self.renaming = Some((id, node.name.clone()));
        }
        response.context_menu(|ui| {
            if ui.button(strings::rename()).clicked() {
                self.renaming = Some((id, node.name.clone()));
                ui.close();
            }
            ui.menu_button(strings::add_child_menu(), |ui| add_menu(ui, Some(id), out));
            if node.parent.is_some() && ui.button(strings::move_to_root()).clicked() {
                out.push(EditRequest::MoveToRoot(id));
                ui.close();
            }
            let delete = ui
                .button(strings::delete())
                .on_hover_text(strings::button_hint(strings::ButtonHint::Delete));
            if delete.clicked() {
                out.push(EditRequest::Remove(id));
                ui.close();
            }
        });
    }
}

/// Entries of the "Add" menu: every primitive, then an empty group. New nodes go under `parent`
/// (`None` = top level). Shared by the top bar and the outliner.
pub(crate) fn add_menu(ui: &mut Ui, parent: Option<NodeId>, out: &mut Vec<EditRequest>) {
    let kinds = PrimitiveKind::ALL
        .into_iter()
        .map(NodeKind::Mesh)
        .chain([NodeKind::Group]);
    for kind in kinds {
        if ui.button(strings::node_kind_name(kind)).clicked() {
            out.push(EditRequest::Add { kind, parent });
            ui.close();
        }
    }
    ui.separator();
    ui.menu_button(strings::menu_planets(), |ui| {
        for kind in space3d_core::PlanetKind::ALL {
            if ui.button(strings::planet_kind_name(kind)).clicked() {
                out.push(EditRequest::AddPlanet { kind, parent });
                ui.close();
            }
        }
    });
    ui.menu_button(strings::menu_stars(), |ui| {
        for kind in space3d_core::StarKind::ALL {
            if ui.button(strings::star_kind_name(kind)).clicked() {
                out.push(EditRequest::AddStar { kind, parent });
                ui.close();
            }
        }
    });
    ui.menu_button(strings::menu_lights(), |ui| {
        for kind in space3d_core::LightKind::ALL {
            if ui.button(strings::light_kind_name(kind)).clicked() {
                out.push(EditRequest::AddLight { kind, parent });
                ui.close();
            }
        }
    });
    ui.menu_button(strings::menu_volumes(), |ui| {
        for shape in space3d_core::VolumeShape::ALL {
            if ui.button(strings::volume_shape_name(shape)).clicked() {
                out.push(EditRequest::AddVolume { shape, parent });
                ui.close();
            }
        }
    });
    ui.menu_button(strings::menu_generators(), |ui| {
        for generator in space3d_core::generators() {
            if ui.button(strings::generator_name(generator.id())).clicked() {
                out.push(EditRequest::AddGenerated {
                    generator: generator.id(),
                    parent,
                });
                ui.close();
            }
        }
    });
}
