//! The "Node graph" and "Compositing preview" panels. The graph is edited here (parameters of the
//! nodes it chains); evaluating it is the application's job: it reads [`CompositePanel::revision`]
//! to know when to evaluate again and hands the picture back as a texture.

use egui::{Align, ComboBox, Layout, RichText, Slider, TextureId, Ui, Vec2};
use space3d_compositor::{BlendMode, Graph, NodeId, NodeKind};

use crate::strings::{self, CompositeText};
use crate::theme;

/// State of both panels.
#[derive(Debug, Default)]
pub struct CompositePanel {
    pub(crate) graph: Graph,
    /// Grows with every edit of the graph.
    pub(crate) revision: u64,
    pub(crate) texture: Option<(TextureId, [u32; 2])>,
    pub(crate) error: Option<String>,
}

impl CompositePanel {
    /// The nodes the output needs, with the controls of their parameters.
    pub(crate) fn show_graph(&mut self, ui: &mut Ui) {
        ui.add_space(6.0);
        let Some(output) = self.graph.output() else {
            return;
        };
        for id in self.graph.order_for(output) {
            let Some(node) = self.graph.node(id) else {
                continue;
            };
            let mut kind = node.kind.clone();
            ui.group(|ui| {
                ui.label(RichText::new(strings::composite_node(&kind)).strong());
                edit(ui, id, &mut kind);
            });
            if self.graph.node(id).is_some_and(|n| n.kind != kind)
                && self.graph.set_kind(id, kind).is_ok()
            {
                self.revision += 1;
            }
        }
        ui.add_space(8.0);
        let reset = ui.button(strings::composite(CompositeText::Reset));
        if reset
            .on_hover_text(strings::composite(CompositeText::ResetHint))
            .clicked()
        {
            self.graph = Graph::default();
            self.revision += 1;
        }
        if let Some(error) = &self.error {
            ui.add_space(6.0);
            ui.label(RichText::new(error).color(theme::ERROR));
        }
    }

    /// The composited picture, fitted to the panel.
    pub(crate) fn show_preview(&mut self, ui: &mut Ui) {
        let Some((texture, [w, h])) = self.texture else {
            ui.vertical_centered(|ui| {
                ui.add_space((ui.available_height() * 0.4).max(0.0));
                let hint = strings::composite(CompositeText::Empty);
                ui.label(RichText::new(hint).color(theme::TEXT_DIM).italics());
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

/// The controls of one node's parameters.
fn edit(ui: &mut Ui, id: NodeId, kind: &mut NodeKind) {
    match kind {
        NodeKind::Source { name } => {
            ui.label(
                RichText::new(format!(
                    "{}: {name}",
                    strings::composite(CompositeText::SourceName)
                ))
                .color(theme::TEXT_DIM),
            );
        }
        NodeKind::Exposure { stops } => {
            ui.horizontal(|ui| {
                ui.label(strings::composite(CompositeText::Stops));
                ui.add(Slider::new(stops, -8.0..=8.0));
            });
        }
        NodeKind::Saturation { amount } => {
            ui.horizontal(|ui| {
                ui.label(strings::composite(CompositeText::Amount));
                ui.add(Slider::new(amount, 0.0..=3.0));
            });
        }
        NodeKind::Mix { mode, factor } => {
            ui.horizontal(|ui| {
                ui.label(strings::composite(CompositeText::Mode));
                ComboBox::from_id_salt(("composite-mode", id.0))
                    .selected_text(strings::blend_mode(*mode))
                    .show_ui(ui, |ui| {
                        for m in BlendMode::ALL {
                            ui.selectable_value(mode, m, strings::blend_mode(m));
                        }
                    });
            });
            ui.horizontal(|ui| {
                ui.label(strings::composite(CompositeText::Factor));
                ui.add(Slider::new(factor, 0.0..=1.0));
            });
        }
        NodeKind::Output => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        panel.error = Some("boom".into());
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
