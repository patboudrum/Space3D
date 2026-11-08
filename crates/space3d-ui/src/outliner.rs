//! The Outliner panel: the scene hierarchy with selection, rename and add / delete actions.
//!
//! The panel only reads the scene; what the user asks for is returned as [`EditRequest`]s and
//! applied by the shell through undo-able commands.

use egui::{Key, RichText, Sense, TextEdit, Ui, collapsing_header::CollapsingState};
use space3d_core::{NodeId, NodeKind, Scene};

use crate::{strings, theme};

/// Something the user asked for in the outliner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum EditRequest {
    /// Change the selection (selection is UI state, not undo-able).
    Select(Option<NodeId>),
    /// Create a node of `kind` under `parent` (`None` = top level).
    Add {
        kind: NodeKind,
        parent: Option<NodeId>,
    },
    /// Delete a node and its descendants.
    Remove(NodeId),
    /// Rename a node.
    Rename(NodeId, String),
    /// Move a node to the top level.
    MoveToRoot(NodeId),
}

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
            if ui.button(strings::add_cube()).clicked() {
                out.push(EditRequest::Add {
                    kind: NodeKind::Cube,
                    parent: selected,
                });
            }
            if ui.button(strings::add_group()).clicked() {
                out.push(EditRequest::Add {
                    kind: NodeKind::Group,
                    parent: selected,
                });
            }
            let delete = ui.add_enabled(selected.is_some(), egui::Button::new(strings::delete()));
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
                    .color(theme::TEXT_DIM)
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
            if ui.button(strings::add_cube_child()).clicked() {
                out.push(EditRequest::Add {
                    kind: NodeKind::Cube,
                    parent: Some(id),
                });
                ui.close();
            }
            if ui.button(strings::add_group_child()).clicked() {
                out.push(EditRequest::Add {
                    kind: NodeKind::Group,
                    parent: Some(id),
                });
                ui.close();
            }
            if node.parent.is_some() && ui.button(strings::move_to_root()).clicked() {
                out.push(EditRequest::MoveToRoot(id));
                ui.close();
            }
            if ui.button(strings::delete()).clicked() {
                out.push(EditRequest::Remove(id));
                ui.close();
            }
        });
    }
}
