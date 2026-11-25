//! The node editor: nodes on a pannable canvas, drawn and edited with the mouse.
//!
//! Drag a node's title to move it, drag from an output port (right) to an input port (left) to
//! link, click a linked input port to unlink, click the cross to delete, right-click the
//! background to add, drag the background to pan (double-click: back to the origin).

use egui::{
    Align2, CornerRadius, FontId, Key, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, Vec2,
};
use space3d_compositor::{Graph, Look, NodeId, NodeKind};

use crate::strings::{self, CompositeText};
use crate::theme;
use nodes::{
    HEADER_H, NODE_W, PORT_R, SNAP, addable, dot, edit, input_at, input_port, link, node_size,
    output_port,
};

/// What the editor remembers between frames.
#[derive(Debug, Default)]
pub(crate) struct CanvasState {
    /// Shift of the canvas, from dragging the background.
    pan: Vec2,
    selected: Option<NodeId>,
    /// The node whose output a link is being dragged from.
    link_from: Option<NodeId>,
    /// Where the background's menu was opened (screen).
    menu_at: Pos2,
    /// Top-left of the canvas on screen at the last frame.
    pub(crate) origin: Pos2,
    /// Why the last edit was refused.
    notice: Option<CompositeText>,
    /// The scene's objects an identifier mask can pick: identifier and name.
    pub(crate) objects: Vec<(u32, String)>,
}

impl CanvasState {
    /// Where the canvas content `position` is on screen.
    fn to_screen(&self, position: [f32; 2]) -> Pos2 {
        self.origin + self.pan + Vec2::from(position)
    }

    fn add(&mut self, graph: &mut Graph, kind: NodeKind, screen: Pos2) {
        let id = graph.add(kind);
        let at = screen - self.origin - self.pan;
        graph.set_position(id, [at.x, at.y]).expect("just added");
        self.selected = Some(id);
        self.notice = None;
    }
}

/// Draws the toolbar and the canvas and applies the edits. Returns whether the graph changed in
/// a way that changes the image (moving a node does not).
pub(crate) fn show(
    ui: &mut Ui,
    graph: &mut Graph,
    state: &mut CanvasState,
    error: Option<&str>,
) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        let add = ui.menu_button(strings::composite(CompositeText::Add), |ui| {
            for kind in addable(graph) {
                if ui.button(strings::composite_node(&kind)).clicked() {
                    let n = graph.nodes().len() as f32 % 8.0;
                    let at = state.origin + Vec2::new(20.0 + 14.0 * n, 20.0 + 14.0 * n);
                    state.add(graph, kind, at + state.pan);
                    changed = true;
                    ui.close();
                }
            }
        });
        add.response
            .on_hover_text(strings::button_hint(strings::ButtonHint::CompositeAdd));
        let looks = ui.menu_button(strings::composite(CompositeText::Looks), |ui| {
            ui.label(
                RichText::new(strings::composite(CompositeText::LooksHint))
                    .color(theme::text_dim()),
            );
            for look in Look::ALL {
                let button = ui.button(strings::composite_look(look));
                if button
                    .on_hover_text(strings::composite_look_hint(look))
                    .clicked()
                {
                    *graph = look.graph();
                    *state = CanvasState {
                        origin: state.origin,
                        ..CanvasState::default()
                    };
                    changed = true;
                    ui.close();
                }
            }
        });
        looks
            .response
            .on_hover_text(strings::composite(CompositeText::LooksHint));
        let reset = ui.button(strings::composite(CompositeText::Reset));
        if reset
            .on_hover_text(strings::composite(CompositeText::ResetHint))
            .clicked()
        {
            *graph = Graph::default();
            *state = CanvasState {
                origin: state.origin,
                ..CanvasState::default()
            };
            changed = true;
        }
        if let Some(notice) = state.notice {
            ui.label(RichText::new(strings::composite(notice)).color(theme::warning()));
        }
        if let Some(error) = error {
            ui.label(RichText::new(error).color(theme::error()));
        }
    });
    changed | canvas(ui, graph, state)
}

fn canvas(ui: &mut Ui, graph: &mut Graph, state: &mut CanvasState) -> bool {
    let mut changed = false;
    let (area, background) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    state.origin = area.min;
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 4, theme::bg_deep());

    if background.dragged() {
        state.pan += background.drag_delta();
    }
    if background.double_clicked() {
        state.pan = Vec2::ZERO;
    }
    if background.clicked() {
        state.selected = None;
    }
    if background.secondary_clicked()
        && let Some(at) = background.interact_pointer_pos()
    {
        state.menu_at = at;
    }
    background.context_menu(|ui| {
        for kind in addable(graph) {
            if ui.button(strings::composite_node(&kind)).clicked() {
                state.add(graph, kind, state.menu_at);
                changed = true;
                ui.close();
            }
        }
    });

    let rects: Vec<(NodeId, Rect)> = graph
        .nodes()
        .iter()
        .map(|n| {
            let size = node_size(&n.kind);
            (n.id, Rect::from_min_size(state.to_screen(n.position), size))
        })
        .collect();
    let rect_of = |id: NodeId| rects.iter().find(|(i, _)| *i == id).map(|(_, r)| *r);

    // Links first, under the nodes.
    for node in graph.nodes() {
        let Some(to) = rect_of(node.id) else { continue };
        for (slot, from) in node.inputs.iter().enumerate() {
            if let Some(from) = from.and_then(rect_of) {
                link(
                    &painter,
                    output_port(from),
                    input_port(to, slot),
                    theme::accent(),
                );
            }
        }
    }
    if let (Some(from), Some(pointer)) = (state.link_from, ui.input(|i| i.pointer.latest_pos()))
        && let Some(from) = rect_of(from)
    {
        link(&painter, output_port(from), pointer, theme::highlight());
    }

    let mut remove = None;
    for &(id, rect) in &rects {
        let Some(node) = graph.node(id).cloned() else {
            continue;
        };
        let selected = state.selected == Some(id);
        painter.rect_filled(rect, 6, theme::bg_raised());
        let outline = if selected {
            theme::accent()
        } else {
            theme::border()
        };
        painter.rect_stroke(rect, 6, Stroke::new(1.0, outline), StrokeKind::Inside);
        let header = Rect::from_min_size(rect.min, Vec2::new(NODE_W, HEADER_H));
        painter.rect_filled(
            header,
            CornerRadius {
                nw: 6,
                ne: 6,
                sw: 0,
                se: 0,
            },
            theme::bg_hover(),
        );
        let title = strings::composite_node(&node.kind);
        painter.text(
            header.left_center() + Vec2::new(10.0, 0.0),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(theme::scaled(13.0)),
            theme::text(),
        );

        let close = Rect::from_center_size(
            header.right_center() - Vec2::new(12.0, 0.0),
            Vec2::splat(16.0),
        );
        let title_bar = Rect::from_min_max(header.min, Pos2::new(close.left(), header.max.y));
        let drag = ui.interact(
            title_bar,
            ui.id().with(("node-title", id.0)),
            Sense::click_and_drag(),
        );
        if drag.clicked() || drag.drag_started() {
            state.selected = Some(id);
        }
        if drag.dragged() {
            let delta = drag.drag_delta();
            let moved = [node.position[0] + delta.x, node.position[1] + delta.y];
            graph.set_position(id, moved).expect("the node exists");
        }
        if node.kind != NodeKind::Output {
            let cross = ui
                .interact(close, ui.id().with(("node-close", id.0)), Sense::click())
                .on_hover_text(strings::composite(CompositeText::Delete));
            let color = if cross.hovered() {
                theme::error()
            } else {
                theme::text_dim()
            };
            painter.text(
                close.center(),
                Align2::CENTER_CENTER,
                "×",
                FontId::proportional(theme::scaled(17.0)),
                color,
            );
            if cross.clicked() {
                remove = Some(id);
            }
        }

        for (slot, from) in node.inputs.iter().enumerate() {
            let at = input_port(rect, slot);
            let hit = Rect::from_center_size(at, Vec2::splat(2.0 * PORT_R + 4.0));
            let port = ui.interact(hit, ui.id().with(("node-in", id.0, slot)), Sense::click());
            let near = state.link_from.is_some()
                && ui
                    .input(|i| i.pointer.latest_pos())
                    .is_some_and(|p| p.distance(at) <= SNAP);
            dot(&painter, at, from.is_some(), port.hovered() || near);
            if port.clicked() && from.is_some() {
                graph.disconnect(id, slot).expect("the slot exists");
                state.notice = None;
                changed = true;
            }
        }
        if node.kind != NodeKind::Output {
            let at = output_port(rect);
            let hit = Rect::from_center_size(at, Vec2::splat(2.0 * PORT_R + 4.0));
            let port = ui.interact(hit, ui.id().with(("node-out", id.0)), Sense::drag());
            dot(
                &painter,
                at,
                true,
                port.hovered() || state.link_from == Some(id),
            );
            if port.drag_started() {
                state.link_from = Some(id);
            }
        }

        let body = Rect::from_min_max(
            rect.min + Vec2::new(14.0, HEADER_H + 4.0),
            rect.max - Vec2::new(8.0, 4.0),
        );
        let mut body_ui =
            ui.new_child(UiBuilder::new().max_rect(body).id_salt(("node-body", id.0)));
        body_ui.set_clip_rect(body.intersect(area));
        body_ui.spacing_mut().slider_width = 60.0;
        // The rail of a slider is the inactive fill: lighter than the node so that it shows.
        body_ui.visuals_mut().widgets.inactive.bg_fill = theme::text_dim().gamma_multiply(0.4);
        let mut kind = node.kind.clone();
        edit(&mut body_ui, id, &mut kind, &state.objects);
        if kind != node.kind && graph.set_kind(id, kind).is_ok() {
            changed = true;
        }
    }

    if state.link_from.is_some() && ui.input(|i| i.pointer.any_released()) {
        let from = state.link_from.take().expect("checked");
        let target = ui
            .input(|i| i.pointer.latest_pos())
            .and_then(|p| input_at(graph, &rects, p));
        if let Some((to, slot)) = target {
            match graph.connect(to, slot, from) {
                Ok(()) => {
                    state.notice = None;
                    changed = true;
                }
                Err(_) => state.notice = Some(CompositeText::Cycle),
            }
        }
    }

    let delete_key = ui.input(|i| i.key_pressed(Key::Delete)) && ui.rect_contains_pointer(area);
    if remove.is_none() && delete_key {
        remove = state
            .selected
            .filter(|id| graph.node(*id).is_some_and(|n| n.kind != NodeKind::Output));
    }
    if let Some(id) = remove
        && graph.remove(id).is_ok()
    {
        state.selected = None;
        state.notice = None;
        changed = true;
    }
    changed
}

mod curves;
mod depth;
mod glare;
mod gradient;
mod lens;
mod lut;
mod mask;
mod nodes;
mod paint;
mod split_tone;
#[cfg(test)]
mod tests;
