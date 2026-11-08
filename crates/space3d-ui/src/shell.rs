//! The application shell: top bar with workspace tabs, docked panels, status bar.

use egui::{Align, Button, Frame, Id, Key, Layout, Margin, Modifiers, RichText};
use egui_dock::{DockArea, TabViewer};
use space3d_core::{
    AddNode, History, NodeId, NodeKind, RemoveNode, RenameNode, ReparentNode, Scene, SceneError,
};

pub use files::{FileOp, FileRequest};

use crate::GpuSummary;
use crate::layout::Layouts;
use crate::outliner::{EditRequest, OutlinerPanel};
use crate::settings::Settings;
use crate::strings;
use crate::theme;
use crate::viewport::{ViewportFrame, ViewportPanel};
use crate::workspace::{Panel, Workspace};

/// UI state of the whole window: layouts of every workspace plus what the status bar shows.
pub struct Shell {
    layouts: Layouts,
    gpu: GpuSummary,
    viewport: ViewportPanel,
    outliner: OutlinerPanel,
    scene: Scene,
    history: History,
    selection: Option<NodeId>,
    files: files::FileState,
    settings: Settings,
    settings_open: bool,
    /// Autosaved project waiting for the user to restore or ignore it.
    recovery: Option<Scene>,
    log_path: Option<std::path::PathBuf>,
    /// Message of the last failed edit or file operation, shown in the status bar until the next success.
    edit_error: Option<String>,
}

impl Shell {
    /// Creates the shell with previously saved (or default) layouts.
    pub fn new(layouts: Layouts, gpu: GpuSummary) -> Self {
        let scene = files::starting_scene();
        let selection = scene.children(None).first().copied();
        Self {
            layouts,
            gpu,
            viewport: ViewportPanel::default(),
            outliner: OutlinerPanel::default(),
            scene,
            history: History::default(),
            selection,
            files: files::FileState::default(),
            settings: Settings::default(),
            settings_open: false,
            recovery: None,
            log_path: None,
            edit_error: None,
        }
    }

    /// The scene being edited.
    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /// Undoes the last edit (no-op if there is none).
    pub fn undo(&mut self) {
        let result = self.history.undo(&mut self.scene);
        self.finish_history_step(result);
    }

    /// Redoes the last undone edit (no-op if there is none).
    pub fn redo(&mut self) {
        let result = self.history.redo(&mut self.scene);
        self.finish_history_step(result);
    }

    /// Like [`Shell::finish_edit`] for undo / redo, which only dirty the project if they did something.
    fn finish_history_step(&mut self, result: Result<Option<&'static str>, SceneError>) {
        if matches!(result, Ok(Some(_))) {
            self.files.mark_dirty();
        }
        self.finish_edit(result.map(drop));
    }

    /// Applies one request from the UI through the command system.
    fn apply(&mut self, request: EditRequest) {
        let scene = &mut self.scene;
        let result = match request {
            EditRequest::Select(selection) => {
                self.selection = selection;
                return;
            }
            EditRequest::Add { kind, parent } => {
                let name = match kind {
                    NodeKind::Cube => strings::new_cube_name(),
                    _ => strings::new_group_name(),
                };
                let id = scene.allocate_id();
                let result = self
                    .history
                    .execute(scene, AddNode::new(id, name, kind).under(parent));
                if result.is_ok() {
                    self.selection = Some(id);
                }
                result
            }
            EditRequest::Remove(id) => self.history.execute(scene, RemoveNode::new(id)),
            EditRequest::Rename(id, name) => self.history.execute(scene, RenameNode::new(id, name)),
            EditRequest::MoveToRoot(id) => self.history.execute(scene, ReparentNode::new(id, None)),
        };
        if result.is_ok() {
            self.files.mark_dirty();
        }
        self.finish_edit(result);
    }

    /// Reports a failed edit (log + status bar) and drops a selection that no longer exists.
    fn finish_edit(&mut self, result: Result<(), SceneError>) {
        match result {
            Ok(()) => self.edit_error = None,
            Err(err) => {
                tracing::error!("scene edit failed: {err}");
                self.edit_error = Some(strings::edit_failed(&err));
            }
        }
        if self.selection.is_some_and(|id| !self.scene.contains(id)) {
            self.selection = None;
        }
    }

    /// Switches the displayed workspace.
    pub fn set_active(&mut self, ws: Workspace) {
        self.layouts.active = ws;
    }

    /// The layouts, for persistence.
    pub fn layouts(&self) -> &Layouts {
        &self.layouts
    }

    /// Sets the texture showing the latest 3D viewport render.
    pub fn set_viewport_texture(&mut self, texture: Option<egui::TextureId>) {
        self.viewport.set_texture(texture);
    }

    /// Size and gestures of the 3D viewport for the frame just drawn (`None` if it is hidden).
    pub fn take_viewport_frame(&mut self) -> Option<ViewportFrame> {
        self.viewport.take_frame()
    }

    /// Draws the whole shell for one frame.
    pub fn show(&mut self, root: &mut egui::Ui) {
        self.viewport.begin_frame();
        self.handle_shortcuts(root);
        self.top_bar(root);
        self.status_bar(root);
        let requests = self.docks(root);
        for request in requests {
            self.apply(request);
        }
        let ctx = root.ctx().clone();
        self.show_dialogs(&ctx);
        self.settings_window(&ctx);
        self.recovery_dialog(&ctx);
    }

    fn handle_shortcuts(&mut self, ui: &egui::Ui) {
        // Leave Ctrl+Z / Ctrl+Y to a focused text field (e.g. renaming a node).
        if !ui.ctx().egui_wants_keyboard_input() {
            let redo_shift =
                ui.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z));
            if redo_shift || ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Y)) {
                self.redo();
            } else if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
                self.undo();
            }
        }
        self.file_shortcuts(ui);
        let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4];
        for (ws, key) in Workspace::ALL.into_iter().zip(keys) {
            if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, key)) {
                self.layouts.active = ws;
            }
        }
    }

    fn top_bar(&mut self, root: &mut egui::Ui) {
        let frame = Frame::new()
            .fill(theme::BG_RAISED)
            .inner_margin(Margin::symmetric(12, 7));
        egui::Panel::top("top_bar").frame(frame).show(root, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Space3D")
                        .strong()
                        .size(16.0)
                        .color(theme::ACCENT),
                );
                ui.add_space(10.0);
                ui.menu_button(strings::menu_file(), |ui| self.file_menu(ui));
                if ui.button(strings::settings_button()).clicked() {
                    self.settings_open = true;
                }
                ui.add_space(4.0);
                for (index, ws) in Workspace::ALL.into_iter().enumerate() {
                    let selected = self.layouts.active == ws;
                    let text = RichText::new(strings::workspace_label(ws));
                    let button = if selected {
                        Button::new(text.strong())
                            .fill(theme::ACCENT.gamma_multiply(0.30))
                            .stroke(egui::Stroke::new(1.0, theme::ACCENT))
                    } else {
                        Button::new(text.color(theme::TEXT_DIM))
                            .fill(egui::Color32::TRANSPARENT)
                            .stroke(egui::Stroke::NONE)
                    };
                    let response = ui
                        .add(button)
                        .on_hover_text(strings::workspace_shortcut_hint(index));
                    if response.clicked() {
                        self.layouts.active = ws;
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(strings::reset_layout()).clicked() {
                        self.layouts.reset(self.layouts.active);
                    }
                    ui.add_space(8.0);
                    let hint = strings::history_hint(
                        &strings::redo(),
                        self.history.redo_label(),
                        "Ctrl+Y",
                    );
                    let redo =
                        ui.add_enabled(self.history.redo_len() > 0, Button::new(strings::redo()));
                    if redo.on_hover_text(hint).clicked() {
                        self.redo();
                    }
                    let hint = strings::history_hint(
                        &strings::undo(),
                        self.history.undo_label(),
                        "Ctrl+Z",
                    );
                    let undo =
                        ui.add_enabled(self.history.undo_len() > 0, Button::new(strings::undo()));
                    if undo.on_hover_text(hint).clicked() {
                        self.undo();
                    }
                });
            });
        });
    }

    fn status_bar(&self, root: &mut egui::Ui) {
        let frame = Frame::new()
            .fill(theme::BG_RAISED)
            .inner_margin(Margin::symmetric(12, 4));
        egui::Panel::bottom("status_bar")
            .frame(frame)
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    let gpu = &self.gpu;
                    ui.label(
                        RichText::new(format!(
                            "{} · {} · {}",
                            gpu.name, gpu.backend, gpu.device_type
                        ))
                        .monospace()
                        .size(12.0)
                        .color(theme::TEXT_DIM),
                    );
                    if let Some(error) = &self.edit_error {
                        ui.label(RichText::new(error).size(12.0).color(theme::ERROR));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(env!("CARGO_PKG_VERSION"))
                                .monospace()
                                .size(12.0)
                                .color(theme::TEXT_DIM),
                        );
                    });
                });
            });
    }

    /// Draws the docked panels; returns what the user asked for in them.
    fn docks(&mut self, root: &mut egui::Ui) -> Vec<EditRequest> {
        let mut requests = Vec::new();
        let ws = self.layouts.active;
        let frame = Frame::new().fill(theme::BG_DEEP);
        egui::CentralPanel::default().frame(frame).show(root, |ui| {
            let style = theme::dock_style(ui.style());
            let dock = self.layouts.dock_mut(ws);
            dock.translations = strings::dock_translations();
            DockArea::new(dock)
                .id(Id::new(("dock", ws)))
                .style(style)
                .show_close_buttons(false)
                .show_leaf_close_all_buttons(false)
                .show_leaf_collapse_buttons(false)
                .show_inside(
                    ui,
                    &mut PanelViewer {
                        viewport: &mut self.viewport,
                        outliner: &mut self.outliner,
                        scene: &self.scene,
                        selection: self.selection,
                        log_path: self.log_path.as_deref(),
                        requests: &mut requests,
                    },
                );
        });
        requests
    }
}

/// Renders the content of each panel (placeholders until the matching phase lands).
struct PanelViewer<'a> {
    viewport: &'a mut ViewportPanel,
    outliner: &'a mut OutlinerPanel,
    scene: &'a Scene,
    selection: Option<NodeId>,
    log_path: Option<&'a std::path::Path>,
    requests: &'a mut Vec<EditRequest>,
}

impl TabViewer for PanelViewer<'_> {
    type Tab = Panel;

    fn title(&mut self, tab: &mut Panel) -> egui::WidgetText {
        strings::panel_title(*tab).into()
    }

    fn id(&mut self, tab: &mut Panel) -> Id {
        Id::new(*tab)
    }

    fn closeable(&mut self, _tab: &mut Panel) -> bool {
        false
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Panel) {
        if *tab == Panel::Viewport {
            self.viewport.show(ui);
            return;
        }
        if *tab == Panel::Outliner {
            self.outliner
                .show(ui, self.scene, self.selection, self.requests);
            return;
        }
        let hint = match tab {
            Panel::Log => strings::log_hint(self.log_path),
            other => strings::panel_hint(*other),
        };
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.4).max(0.0));
            ui.label(RichText::new(hint).color(theme::TEXT_DIM).italics());
        });
    }
}

mod files;
mod session;

#[cfg(test)]
mod tests;
