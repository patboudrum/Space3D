//! The extrude / inset / bevel buttons shown over the viewport while a face is selected.

use egui::{Align, DragValue, Layout, Rect, Ui, UiBuilder, Vec2};
use space3d_core::MeshOp;

use super::{SelectMode, ViewportContext, ViewportPanel};
use crate::outliner::EditRequest;
use crate::strings;

/// Amounts typed next to the face-tool buttons (kept between uses, in local units).
#[derive(Debug, Clone, Copy)]
pub(super) struct ToolAmounts {
    extrude: f64,
    inset: f64,
    bevel: f64,
}

impl Default for ToolAmounts {
    fn default() -> Self {
        Self {
            extrude: 0.5,
            inset: 0.2,
            bevel: 0.1,
        }
    }
}

impl ViewportPanel {
    /// Extrude / inset / bevel buttons with their amounts, shown while a face is selected.
    pub(super) fn face_tools(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        ctx: &ViewportContext,
        out: &mut Vec<EditRequest>,
    ) {
        #[cfg(test)]
        self.tool_rects.clear();
        let (Some(node), Some(face)) = (ctx.selection, ctx.face) else {
            return;
        };
        if self.mode != SelectMode::Face {
            return;
        }
        let builder = UiBuilder::new()
            .max_rect(rect.shrink(8.0).translate(Vec2::new(0.0, 34.0)))
            .layout(Layout::right_to_left(Align::TOP));
        ui.scope_builder(builder, |ui| {
            let mut tool =
                |ui: &mut Ui, op: MeshOp, amount: &mut f64, label: String, hint: String| {
                    let field = ui.add(
                        DragValue::new(amount)
                            .speed(0.01)
                            .fixed_decimals(2)
                            .range(-1000.0..=1000.0),
                    );
                    let response = ui.button(label).on_hover_text(hint);
                    self.overlay_rects.push(field.rect);
                    self.overlay_rects.push(response.rect);
                    #[cfg(test)]
                    self.tool_rects.push((op, response.rect));
                    if response.clicked() {
                        out.push(EditRequest::MeshOp {
                            node,
                            face,
                            op,
                            amount: *amount,
                        });
                    }
                    ui.add_space(8.0);
                };
            let a = &mut self.amounts;
            tool(
                ui,
                MeshOp::Bevel,
                &mut a.bevel,
                strings::op_bevel(),
                strings::op_bevel_hint(),
            );
            tool(
                ui,
                MeshOp::Inset,
                &mut a.inset,
                strings::op_inset(),
                strings::op_inset_hint(),
            );
            tool(
                ui,
                MeshOp::Extrude,
                &mut a.extrude,
                strings::op_extrude(),
                strings::op_extrude_hint(),
            );
        });
    }
}
