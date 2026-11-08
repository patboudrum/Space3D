//! The application shell: top bar with workspace tabs, docked panels, status bar.

use egui::{Align, Button, Frame, Id, Key, Layout, Margin, Modifiers, RichText};
use egui_dock::{DockArea, TabViewer};

use crate::GpuSummary;
use crate::layout::Layouts;
use crate::strings;
use crate::theme;
use crate::viewport::{ViewportFrame, ViewportPanel};
use crate::workspace::{Panel, Workspace};

/// UI state of the whole window: layouts of every workspace plus what the status bar shows.
pub struct Shell {
    layouts: Layouts,
    gpu: GpuSummary,
    viewport: ViewportPanel,
}

impl Shell {
    /// Creates the shell with previously saved (or default) layouts.
    pub fn new(layouts: Layouts, gpu: GpuSummary) -> Self {
        Self {
            layouts,
            gpu,
            viewport: ViewportPanel::default(),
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
        self.docks(root);
    }

    fn handle_shortcuts(&mut self, ui: &egui::Ui) {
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
                ui.add_space(14.0);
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
                    if ui.button(strings::RESET_LAYOUT).clicked() {
                        self.layouts.reset(self.layouts.active);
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

    fn docks(&mut self, root: &mut egui::Ui) {
        let ws = self.layouts.active;
        let frame = Frame::new().fill(theme::BG_DEEP);
        egui::CentralPanel::default().frame(frame).show(root, |ui| {
            let style = theme::dock_style(ui.style());
            DockArea::new(self.layouts.dock_mut(ws))
                .id(Id::new(("dock", ws)))
                .style(style)
                .show_close_buttons(false)
                .show_leaf_close_all_buttons(false)
                .show_leaf_collapse_buttons(false)
                .show_inside(
                    ui,
                    &mut PanelViewer {
                        viewport: &mut self.viewport,
                    },
                );
        });
    }
}

/// Renders the content of each panel (placeholders until the matching phase lands).
struct PanelViewer<'a> {
    viewport: &'a mut ViewportPanel,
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
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.4).max(0.0));
            ui.label(
                RichText::new(strings::panel_hint(*tab))
                    .color(theme::TEXT_DIM)
                    .italics(),
            );
        });
    }
}
