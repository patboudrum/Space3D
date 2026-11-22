//! The "Node graph" and "Compositing preview" panels. The graph is edited here (parameters of the
//! nodes it chains); evaluating it is the application's job: it reads [`CompositePanel::revision`]
//! to know when to evaluate again and hands the picture back as a texture.

use egui::{Align, Layout, RichText, TextureId, Ui, Vec2};
use space3d_compositor::{Graph, NodeKind};
use space3d_core::{NodeId, Scene};

use crate::composite_canvas::{self, CanvasState};
use crate::composite_export::ExportBar;
use crate::shell::ImageFailure;
use crate::strings::{self, CompositeText};
use crate::theme;

/// What the tracer's identifier pass writes for a scene node: its number plus one (0 is
/// "nothing"). The identifier masks of the compositing graph select objects by it.
pub fn object_id(node: NodeId) -> u32 {
    (node.raw() as u32).saturating_add(1)
}

/// State of both panels.
#[derive(Debug, Default)]
pub struct CompositePanel {
    pub(crate) graph: Graph,
    /// The graph the project holds (the one the last undo step left).
    pub(crate) committed: Graph,
    /// Grows with every edit of the graph.
    pub(crate) revision: u64,
    pub(crate) texture: Option<(TextureId, [u32; 2])>,
    pub(crate) error: Option<ImageFailure>,
    /// Whether the application is still evaluating the graph.
    pub(crate) busy: bool,
    pub(crate) canvas: CanvasState,
    pub(crate) export: ExportBar,
}

impl CompositePanel {
    /// Lists the scene's nodes for the identifier masks to pick from (only when the graph has
    /// one: the scene is not walked otherwise).
    pub(crate) fn set_objects(&mut self, scene: &Scene) {
        let wanted = self
            .graph
            .nodes()
            .iter()
            .any(|n| matches!(n.kind, NodeKind::IdMask { .. }));
        self.canvas.objects = if wanted {
            scene
                .walk()
                .into_iter()
                .filter_map(|(id, _)| Some((object_id(id), scene.node(id)?.name.clone())))
                .collect()
        } else {
            Vec::new()
        };
    }

    /// The node editor: nodes, links and the controls of their parameters.
    pub(crate) fn show_graph(&mut self, ui: &mut Ui) {
        let error = self.error.as_ref().map(strings::image_failure);
        if composite_canvas::show(ui, &mut self.graph, &mut self.canvas, error.as_deref()) {
            self.revision += 1;
        }
    }

    /// The composited picture, fitted to the panel.
    pub(crate) fn show_preview(&mut self, ui: &mut Ui) {
        self.export.show(ui, self.texture.is_some());
        if self.busy {
            // A corner note: the picture on show is the previous one, until the new one lands.
            ui.painter().text(
                ui.max_rect().left_top() + Vec2::new(8.0, 6.0),
                egui::Align2::LEFT_TOP,
                strings::composite(CompositeText::Busy),
                egui::FontId::proportional(theme::scaled(13.0)),
                theme::text_dim(),
            );
        }
        let Some((texture, [w, h])) = self.texture else {
            ui.vertical_centered(|ui| {
                ui.add_space((ui.available_height() * 0.4).max(0.0));
                let hint = strings::composite(CompositeText::Empty);
                ui.label(RichText::new(hint).color(theme::text_dim()).italics());
            });
            return;
        };
        let avail = ui.available_size();
        let scale = (avail.x / w as f32).min(avail.y / h as f32).max(0.01);
        let size = Vec2::new(w as f32, h as f32) * scale;
        ui.with_layout(Layout::top_down(Align::Center), |ui| {
            ui.add_space(((avail.y - size.y) * 0.5).max(0.0));
            ui.image((texture, size));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use space3d_compositor::{BlendMode, NodeKind};

    fn frame(ctx: &egui::Context, panel: &mut CompositePanel) {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            panel.show_graph(ui);
            panel.show_preview(ui);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn the_panels_draw_without_a_picture_and_with_one_and_do_not_edit_by_themselves() {
        let ctx = egui::Context::default();
        let mut panel = CompositePanel::default();
        frame(&ctx, &mut panel);
        let texture = ctx.load_texture(
            "t",
            egui::ColorImage::filled([64, 36], egui::Color32::GRAY),
            egui::TextureOptions::LINEAR,
        );
        panel.texture = Some((texture.id(), [64, 36]));
        panel.error = Some(ImageFailure::NoRender);
        frame(&ctx, &mut panel);
        assert_eq!(panel.revision, 0);
        assert_eq!(panel.graph, Graph::default());
    }

    #[test]
    fn a_graph_with_a_mix_node_draws() {
        let ctx = egui::Context::default();
        let mut panel = CompositePanel::default();
        let order = panel.graph.order_for(panel.graph.output().unwrap());
        let mix = panel.graph.add(NodeKind::Mix {
            mode: BlendMode::Screen,
            factor: 0.5,
        });
        panel.graph.connect(mix, 0, order[0]).unwrap();
        panel.graph.connect(order[3], 0, mix).unwrap();
        frame(&ctx, &mut panel);
        assert_eq!(panel.revision, 0);
    }
}
