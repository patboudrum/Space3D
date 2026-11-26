//! The viewport's overlays: the selection-mode and gizmo buttons, the symmetry buttons and the
//! texts drawn over the image (gesture cheat-sheet, selected faces or elements).

use egui::{Align, Align2, Button, Layout, Rect, RichText, Ui, UiBuilder, Vec2};
use space3d_core::Axis;

use super::{GizmoMode, SelectMode, ViewportContext, ViewportPanel, focus};
use crate::outliner::EditRequest;
use crate::{strings, theme};

impl ViewportPanel {
    pub(super) fn set_mode(
        &mut self,
        mode: SelectMode,
        ctx: &ViewportContext,
        out: &mut Vec<EditRequest>,
    ) {
        let holds_selection = match self.mode {
            SelectMode::Object => false,
            SelectMode::Face => !ctx.faces.is_empty(),
            SelectMode::Edge | SelectMode::Vertex => ctx.elements.of(ctx.selection).is_some(),
        };
        if mode != self.mode && holds_selection {
            // Changing the kind of element drops the old selection.
            out.push(EditRequest::Select(ctx.selection));
        }
        self.mode = mode;
    }

    /// Selection-mode and gizmo buttons in the top-right corner.
    pub(super) fn toolbar(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        ctx: &ViewportContext,
        out: &mut Vec<EditRequest>,
    ) {
        self.overlay_rects.clear();
        #[cfg(test)]
        self.symmetry_rects.clear();
        let mut rects = Vec::new();
        let builder = UiBuilder::new()
            .max_rect(rect.shrink(8.0))
            .layout(Layout::right_to_left(Align::TOP));
        ui.scope_builder(builder, |ui| {
            theme::over_scene(ui);
            let mut tool_button = |ui: &mut Ui, tool: GizmoMode, label: String, key: &str| {
                let text = format!("{label} ({key})");
                let selected = self.tool == tool;
                let response = ui
                    .add(Button::selectable(selected, RichText::new(label)))
                    .on_hover_text(text);
                rects.push(response.rect);
                if response.clicked() {
                    self.tool = tool;
                }
            };
            tool_button(ui, GizmoMode::Scale, strings::tool_scale(), "R");
            tool_button(ui, GizmoMode::Rotate, strings::tool_rotate(), "E");
            tool_button(ui, GizmoMode::Move, strings::tool_move(), "W");
            ui.add_space(12.0);
            let mut mode_button = |ui: &mut Ui, mode: SelectMode, label: String, key: &str| {
                let selected = self.mode == mode;
                let button = Button::selectable(selected, RichText::new(label));
                let response = ui.add(button).on_hover_text(format!("({key})"));
                rects.push(response.rect);
                if response.clicked() {
                    self.set_mode(mode, ctx, out);
                }
            };
            mode_button(ui, SelectMode::Vertex, strings::mode_vertex(), "4");
            mode_button(ui, SelectMode::Edge, strings::mode_edge(), "3");
            mode_button(ui, SelectMode::Face, strings::mode_face(), "2");
            mode_button(ui, SelectMode::Object, strings::mode_object(), "1");
        });
        if self.mode != SelectMode::Object {
            // Under the face info (top left), where it cannot run into the tools on the right.
            let builder = UiBuilder::new()
                .max_rect(rect.shrink(8.0).translate(Vec2::new(0.0, 34.0)))
                .layout(Layout::left_to_right(Align::TOP));
            ui.scope_builder(builder, |ui| {
                theme::over_scene(ui);
                ui.label(strings::symmetry_label());
                for axis in Axis::ALL {
                    let selected = self.symmetry == Some(axis);
                    let label = axis.id().to_uppercase();
                    let response = ui
                        .add(Button::selectable(selected, RichText::new(label)))
                        .on_hover_text(strings::symmetry_hint());
                    rects.push(response.rect);
                    #[cfg(test)]
                    self.symmetry_rects.push((axis, response.rect));
                    if response.clicked() {
                        self.symmetry = if selected { None } else { Some(axis) };
                    }
                }
            });
        }
        self.overlay_rects.extend(rects);
    }

    /// Gesture cheat-sheet (bottom left) and the selected face (top left).
    pub(super) fn overlay_texts(&self, ui: &Ui, rect: Rect, ctx: &ViewportContext) {
        let label = |text: String, anchor: Align2, at: egui::Pos2| {
            focus::overlay_label(ui, text, anchor, at);
        };
        label(
            strings::viewport_hint(),
            Align2::LEFT_BOTTOM,
            rect.left_bottom() + Vec2::new(10.0, -10.0),
        );
        if let (Some(id), Some(&face)) = (ctx.selection, ctx.faces.last())
            && let Some(node) = ctx.scene.node(id)
        {
            let text = match ctx.faces.len() {
                1 => strings::face_info(&node.name, face),
                n => strings::faces_info(&node.name, n),
            };
            label(
                text,
                Align2::LEFT_TOP,
                rect.left_top() + Vec2::new(10.0, 10.0),
            );
        }
        if let (Some(id), Some(sel)) = (ctx.selection, ctx.elements.of(ctx.selection))
            && let Some(node) = ctx.scene.node(id)
        {
            let text = if sel.edges.is_empty() {
                strings::vertices_info(&node.name, sel.vertices.len())
            } else {
                strings::edges_info(&node.name, sel.edges.len())
            };
            label(
                text,
                Align2::LEFT_TOP,
                rect.left_top() + Vec2::new(10.0, 10.0),
            );
        }
    }
}
