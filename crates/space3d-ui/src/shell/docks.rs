//! The docked panels: the dock area and the viewer that draws each panel's content.

use egui::{Frame, Id, RichText};
use egui_dock::{DockArea, TabViewer};
use space3d_core::{NodeId, Scene};

use super::tour::TourTarget;
use super::{Shell, tour};
use crate::composite_panel::CompositePanel;
use crate::log_panel::LogPanel;
use crate::outliner::{EditRequest, OutlinerPanel};
use crate::properties::PropertiesPanel;
use crate::render_panel::RenderPanel;
use crate::render_settings::RenderSettings;
use crate::scene_objects::Preview;
use crate::strings;
use crate::theme;
use crate::viewport::{ViewportContext, ViewportPanel, ViewportView};
use crate::workspace::Panel;

impl Shell {
    /// Draws the docked panels; returns what the user asked for in them.
    pub(super) fn docks(&mut self, root: &mut egui::Ui) -> Vec<EditRequest> {
        let mut requests = Vec::new();
        let ws = self.layouts.active;
        let frame = Frame::new().fill(theme::bg_deep());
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
                        log: &mut self.log,
                        properties: &mut self.properties,
                        render: (&mut self.render, &mut self.settings.render),
                        composite: &mut self.composite,
                        scene: &self.scene,
                        selection: self.selection,
                        faces: &self.faces,
                        elements: &self.elements,
                        mesh_preview: &self.face_preview,
                        modifier_preview: &self.modifier_preview,
                        preview: self.preview,
                        view: self.view,
                        log_path: self.log_path.as_deref(),
                        requests: &mut requests,
                        tour: &mut self.tour,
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
    log: &'a mut LogPanel,
    properties: &'a mut PropertiesPanel,
    render: (&'a mut RenderPanel, &'a mut RenderSettings),
    composite: &'a mut CompositePanel,
    scene: &'a Scene,
    selection: Option<NodeId>,
    faces: &'a [u32],
    elements: &'a space3d_core::ElementSelection,
    mesh_preview: &'a crate::scene_objects::MeshPreview,
    modifier_preview: &'a crate::scene_objects::ModifierPreview,
    preview: Preview,
    view: Option<ViewportView>,
    log_path: Option<&'a std::path::Path>,
    requests: &'a mut Vec<EditRequest>,
    tour: &'a mut tour::Tour,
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
        let target = match tab {
            Panel::Viewport => Some(TourTarget::Viewport),
            Panel::Outliner => Some(TourTarget::Outliner),
            Panel::Properties => Some(TourTarget::Properties),
            _ => None,
        };
        if let Some(target) = target {
            self.tour.note(target, ui.max_rect());
        }
        if *tab == Panel::Viewport {
            let context = ViewportContext {
                scene: self.scene,
                selection: self.selection,
                faces: self.faces,
                elements: self.elements,
                mesh_preview: self.mesh_preview,
                modifier_preview: self.modifier_preview,
                preview: self.preview,
                view: self.view,
            };
            self.viewport.show(ui, &context, self.requests);
            return;
        }
        if *tab == Panel::Outliner {
            self.outliner
                .show(ui, self.scene, self.selection, self.requests);
            return;
        }
        if *tab == Panel::Properties {
            self.properties
                .show(ui, self.scene, (self.selection, self.faces), self.requests);
            return;
        }
        match tab {
            Panel::RenderSettings => return self.render.0.show_settings(ui, self.render.1),
            Panel::RenderPreview => return self.render.0.show_preview(ui),
            Panel::NodeGraph => {
                self.composite.set_objects(self.scene);
                return self.composite.show_graph(ui);
            }
            Panel::CompositePreview => return self.composite.show_preview(ui),
            Panel::Log => return self.log.show(ui, self.log_path),
            _ => {}
        }
        let hint = strings::panel_hint(*tab);
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.4).max(0.0));
            ui.label(RichText::new(hint).color(theme::text_dim()).italics());
        });
    }
}
