//! The extrude / inset / bevel buttons shown over the viewport while a face is selected.

use egui::{Align, DragValue, Layout, Rect, Response, Ui, UiBuilder, Vec2};
use space3d_core::{BevelShape, MAX_BEVEL_SEGMENTS, MeshOp, RegionMode};

use super::{SelectMode, ViewportContext, ViewportPanel};
use crate::outliner::EditRequest;
use crate::{strings, theme};

/// Amounts typed next to the face-tool buttons (kept between uses, in local units).
#[derive(Debug, Clone, Copy)]
pub(super) struct ToolAmounts {
    extrude: f64,
    inset: f64,
    bevel: f64,
    /// Segments and roundness of the bevel.
    pub(super) shape: BevelShape,
    /// Whether faces that touch work as one region or each on its own.
    mode: RegionMode,
}

impl Default for ToolAmounts {
    fn default() -> Self {
        Self {
            extrude: 0.5,
            inset: 0.2,
            bevel: 0.1,
            shape: BevelShape::default(),
            mode: RegionMode::Region,
        }
    }
}

impl ToolAmounts {
    /// The amount kept for `op`.
    pub(super) fn get(&self, op: MeshOp) -> f64 {
        match op {
            MeshOp::Extrude => self.extrude,
            MeshOp::Inset => self.inset,
            MeshOp::Bevel => self.bevel,
        }
    }

    /// Keeps `amount` as the one of `op`.
    pub(super) fn set(&mut self, op: MeshOp, amount: f64) {
        match op {
            MeshOp::Extrude => self.extrude = amount,
            MeshOp::Inset => self.inset = amount,
            MeshOp::Bevel => self.bevel = amount,
        }
    }
}

/// The request that runs `op` by `amount` on what is selected in `select` mode: the faces (any
/// operator) or the edges / vertices (bevel only). `None` when nothing fitting is selected.
pub(super) fn op_request(
    select: SelectMode,
    ctx: &ViewportContext,
    op: MeshOp,
    amount: f64,
    a: &ToolAmounts,
) -> Option<EditRequest> {
    let node = ctx.selection?;
    match select {
        SelectMode::Face if !ctx.faces.is_empty() => Some(EditRequest::MeshOp {
            node,
            faces: ctx.faces.to_vec(),
            op,
            amount,
            mode: a.mode,
            shape: a.shape,
        }),
        SelectMode::Edge if op == MeshOp::Bevel => {
            let edges = ctx.elements.of(ctx.selection)?.edges.clone();
            (!edges.is_empty()).then_some(EditRequest::BevelEdges {
                node,
                edges,
                amount,
                shape: a.shape,
            })
        }
        SelectMode::Vertex if op == MeshOp::Bevel => {
            let vertices = ctx.elements.of(ctx.selection)?.vertices.clone();
            (!vertices.is_empty()).then_some(EditRequest::BevelVertices {
                node,
                vertices,
                amount,
                shape: a.shape,
            })
        }
        _ => None,
    }
}

/// While one of `fields` is being dragged, previews `request`; when the drag ends, drops the
/// preview (the button applies the value).
fn track_drag(
    out: &mut Vec<EditRequest>,
    fields: &[&Response],
    request: impl FnOnce() -> Option<EditRequest>,
) {
    if fields.iter().any(|f| f.dragged()) {
        out.extend(request().map(|r| EditRequest::PreviewOp(Box::new(r))));
    } else if fields.iter().any(|f| f.drag_stopped()) {
        out.push(EditRequest::CancelPreview);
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
        {
            self.tool_rects.clear();
            self.mode_rect = None;
        }
        if matches!(self.mode, SelectMode::Edge | SelectMode::Vertex) {
            return self.edge_tools(ui, rect, ctx, out);
        }
        if ctx.selection.is_none() || ctx.faces.is_empty() || self.mode != SelectMode::Face {
            return;
        }
        let builder = UiBuilder::new()
            .max_rect(rect.shrink(8.0).translate(Vec2::new(0.0, 34.0)))
            .layout(Layout::right_to_left(Align::TOP));
        let amounts = self.amounts;
        let select = self.mode;
        let mut extra = Vec::new();
        ui.scope_builder(builder, |ui| {
            theme::over_scene(ui);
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
                    let request = op_request(select, ctx, op, *amount, &amounts);
                    if response.clicked() {
                        out.extend(request);
                    } else {
                        track_drag(out, &[&field], || request);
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
            if ctx.faces.len() > 1 {
                // Region or individual: only matters when several faces are selected.
                let label = match a.mode {
                    RegionMode::Region => strings::op_mode_region(),
                    RegionMode::Individual => strings::op_mode_individual(),
                };
                let response = ui.button(label).on_hover_text(strings::op_mode_hint());
                self.overlay_rects.push(response.rect);
                #[cfg(test)]
                {
                    self.mode_rect = Some(response.rect);
                }
                if response.clicked() {
                    a.mode = match a.mode {
                        RegionMode::Region => RegionMode::Individual,
                        RegionMode::Individual => RegionMode::Region,
                    };
                }
            }
        });
        // The bevel shape sits on a second row so that the first one stays as narrow as before.
        let second = UiBuilder::new()
            .max_rect(rect.shrink(8.0).translate(Vec2::new(0.0, 62.0)))
            .layout(Layout::right_to_left(Align::TOP));
        ui.scope_builder(second, |ui| {
            theme::over_scene(ui);
            let [profile, segments] = shape_fields(ui, &mut self.amounts.shape);
            extra.extend([profile.rect, segments.rect]);
            // The shape only matters to the bevel: that is what its fields preview.
            track_drag(out, &[&profile, &segments], || {
                let mut a = amounts;
                a.shape = self.amounts.shape;
                op_request(select, ctx, MeshOp::Bevel, amounts.bevel, &a)
            });
        });
        self.overlay_rects.extend(extra);
    }
}

impl ViewportPanel {
    /// The bevel button with its width, shown while edges (or vertices) are selected.
    fn edge_tools(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        ctx: &ViewportContext,
        out: &mut Vec<EditRequest>,
    ) {
        let Some(sel) = ctx.elements.of(ctx.selection) else {
            return;
        };
        let vertices = self.mode == SelectMode::Vertex;
        if (vertices && sel.vertices.is_empty()) || (!vertices && sel.edges.is_empty()) {
            return;
        }
        let builder = UiBuilder::new()
            .max_rect(rect.shrink(8.0).translate(Vec2::new(0.0, 34.0)))
            .layout(Layout::right_to_left(Align::TOP));
        let select = self.mode;
        ui.scope_builder(builder, |ui| {
            theme::over_scene(ui);
            let field = ui.add(
                DragValue::new(&mut self.amounts.bevel)
                    .speed(0.01)
                    .fixed_decimals(2)
                    .range(-1000.0..=1000.0),
            );
            let button = ui.button(strings::op_bevel()).on_hover_text(if vertices {
                strings::op_bevel_vertices_hint()
            } else {
                strings::op_bevel_edges_hint()
            });
            self.overlay_rects.push(field.rect);
            self.overlay_rects.push(button.rect);
            #[cfg(test)]
            self.tool_rects.push((MeshOp::Bevel, button.rect));
            let [profile, segments] = shape_fields(ui, &mut self.amounts.shape);
            self.overlay_rects.extend([profile.rect, segments.rect]);
            let a = self.amounts;
            let request = op_request(select, ctx, MeshOp::Bevel, a.bevel, &a);
            if button.clicked() {
                out.extend(request);
            } else {
                track_drag(out, &[&field, &profile, &segments], || request);
            }
        });
    }
}

/// The segments and profile fields next to a bevel button; returns their responses (profile, segments).
fn shape_fields(ui: &mut Ui, shape: &mut BevelShape) -> [Response; 2] {
    // Right-to-left layout: the profile is added first so that segments read first.
    let profile = ui
        .add(
            DragValue::new(&mut shape.profile)
                .speed(0.01)
                .fixed_decimals(2)
                .range(0.0..=1.0)
                .prefix(strings::op_profile_prefix()),
        )
        .on_hover_text(strings::op_profile_hint());
    let segments = ui
        .add(
            DragValue::new(&mut shape.segments)
                .speed(0.1)
                .range(1..=MAX_BEVEL_SEGMENTS)
                .prefix(strings::op_segments_prefix()),
        )
        .on_hover_text(strings::op_segments_hint());
    [profile, segments]
}
