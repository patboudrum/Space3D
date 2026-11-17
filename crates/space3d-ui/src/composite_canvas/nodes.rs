//! Geometry and drawing of the editor's nodes: sizes, ports, links and the controls inside.

use egui::epaint::CubicBezierShape;
use egui::{Color32, Pos2, Rect, RichText, Slider, Stroke, Ui, Vec2};
use space3d_compositor::{BlendMode, Graph, NodeId, NodeKind, SOURCE_NAMES};

use crate::strings::{self, CompositeText};
use crate::theme;

pub(super) const NODE_W: f32 = 220.0;
pub(super) const HEADER_H: f32 = 22.0;
const PORT_STEP: f32 = 20.0;
pub(super) const PORT_R: f32 = 5.0;
/// Distance from a port within which a dropped link snaps to it.
pub(super) const SNAP: f32 = 14.0;

/// Height of the controls inside a node.
fn body_height(kind: &NodeKind) -> f32 {
    match kind {
        NodeKind::Source { .. } => 26.0,
        NodeKind::Exposure { .. } | NodeKind::Saturation { .. } => 26.0,
        NodeKind::Mix { .. } => 54.0,
        NodeKind::Glare { mode, .. } => super::glare::body_height(*mode),
        NodeKind::Curves { .. } => super::curves::BODY_HEIGHT,
        NodeKind::SplitTone { .. } => super::split_tone::BODY_HEIGHT,
        NodeKind::Lut { .. } => super::lut::BODY_HEIGHT,
        NodeKind::Vignette { .. }
        | NodeKind::ChromaticAberration { .. }
        | NodeKind::Grain { .. }
        | NodeKind::Sharpen { .. } => super::lens::body_height(kind),
        NodeKind::DepthOfField { .. } | NodeKind::DepthFog { .. } => {
            super::depth::body_height(kind)
        }
        NodeKind::Output => 0.0,
    }
}

/// Size of a node on the canvas.
pub(crate) fn node_size(kind: &NodeKind) -> Vec2 {
    let ports = kind.input_count() as f32 * PORT_STEP;
    Vec2::new(NODE_W, HEADER_H + body_height(kind).max(ports) + 10.0)
}

/// Where input `slot` of a node drawn in `rect` is.
pub(crate) fn input_port(rect: Rect, slot: usize) -> Pos2 {
    Pos2::new(
        rect.left(),
        rect.top() + HEADER_H + 11.0 + PORT_STEP * slot as f32,
    )
}

/// Where the output of a node drawn in `rect` is.
pub(crate) fn output_port(rect: Rect) -> Pos2 {
    Pos2::new(rect.right(), rect.top() + HEADER_H + 11.0)
}

/// The input port nearest to `at` (within [`SNAP`]) among the nodes drawn in `rects`.
pub(crate) fn input_at(
    graph: &Graph,
    rects: &[(NodeId, Rect)],
    at: Pos2,
) -> Option<(NodeId, usize)> {
    let mut best: Option<(f32, NodeId, usize)> = None;
    for &(id, rect) in rects {
        let slots = graph.node(id).map_or(0, |n| n.inputs.len());
        for slot in 0..slots {
            let d = input_port(rect, slot).distance(at);
            if d <= SNAP && best.is_none_or(|(b, ..)| d < b) {
                best = Some((d, id, slot));
            }
        }
    }
    best.map(|(_, id, slot)| (id, slot))
}

/// The nodes a menu offers (an output only when the graph has none).
pub(super) fn addable(graph: &Graph) -> Vec<NodeKind> {
    let mut kinds = vec![
        NodeKind::Source {
            name: "image".into(),
        },
        NodeKind::Exposure { stops: 0.0 },
        NodeKind::Saturation { amount: 1.0 },
        NodeKind::Mix {
            mode: BlendMode::Mix,
            factor: 0.5,
        },
        NodeKind::glare(),
        NodeKind::curves(),
        NodeKind::split_tone(),
        NodeKind::lut(),
        NodeKind::vignette(),
        NodeKind::chromatic_aberration(),
        NodeKind::grain(),
        NodeKind::sharpen(),
        NodeKind::depth_of_field(),
        NodeKind::depth_fog(),
    ];
    if graph.output().is_none() {
        kinds.push(NodeKind::Output);
    }
    kinds
}

/// A curve from an output to an input, leaving and arriving horizontally.
pub(super) fn link(painter: &egui::Painter, from: Pos2, to: Pos2, color: Color32) {
    let reach = ((to.x - from.x).abs() * 0.5).max(40.0);
    let points = [
        from,
        from + Vec2::new(reach, 0.0),
        to - Vec2::new(reach, 0.0),
        to,
    ];
    painter.add(CubicBezierShape::from_points_stroke(
        points,
        false,
        Color32::TRANSPARENT,
        Stroke::new(2.0, color),
    ));
}

pub(super) fn dot(painter: &egui::Painter, at: Pos2, filled: bool, lit: bool) {
    let fill = if filled {
        theme::ACCENT
    } else {
        theme::BG_DEEP
    };
    let edge = if lit {
        theme::GIZMO_ACTIVE
    } else {
        theme::TEXT_DIM
    };
    painter.circle(at, PORT_R, fill, Stroke::new(1.5, edge));
}

/// The controls of one node's parameters.
pub(super) fn edit(ui: &mut Ui, id: NodeId, kind: &mut NodeKind) {
    match kind {
        NodeKind::Source { name } => {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(strings::composite(CompositeText::SourceName))
                        .color(theme::TEXT_DIM),
                );
                egui::ComboBox::from_id_salt(("composite-source", id.0))
                    .selected_text(strings::composite_source(name))
                    .show_ui(ui, |ui| {
                        for known in SOURCE_NAMES {
                            ui.selectable_value(
                                name,
                                known.to_owned(),
                                strings::composite_source(known),
                            );
                        }
                    });
            });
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
                egui::ComboBox::from_id_salt(("composite-mode", id.0))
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
        NodeKind::Glare { .. } => super::glare::edit(ui, id, kind),
        NodeKind::Curves { .. } => super::curves::edit(ui, id, kind),
        NodeKind::SplitTone { .. } => super::split_tone::edit(ui, kind),
        NodeKind::Lut { .. } => super::lut::edit(ui, id, kind),
        NodeKind::Vignette { .. }
        | NodeKind::ChromaticAberration { .. }
        | NodeKind::Grain { .. }
        | NodeKind::Sharpen { .. } => super::lens::edit(ui, kind),
        NodeKind::DepthOfField { .. } | NodeKind::DepthFog { .. } => super::depth::edit(ui, kind),
        NodeKind::Output => {}
    }
}
