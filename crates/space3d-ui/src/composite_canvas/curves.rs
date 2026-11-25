//! The controls of a curves node: a channel choice and a curve drawn in a square that is edited
//! with the mouse (click to add a point, drag to move it, double-click or right-click to remove).

use egui::{Color32, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2};
use space3d_compositor::{Curve, MIN_POINT_GAP, NodeId, NodeKind};

use crate::strings::{self, CompositeText};
use crate::theme;

/// Side of the square the curve is drawn in.
const SIDE: f32 = 150.0;
const ROW: f32 = 26.0;
/// Distance from a point within which a press picks it.
const PICK: f32 = 9.0;
const HANDLE_R: f32 = 4.5;
/// How many segments the drawn curve has.
const SEGMENTS: usize = 64;

/// Height of the controls: the channel choice, the square and the reset button.
pub(super) const BODY_HEIGHT: f32 = ROW + SIDE + ROW + 8.0;

/// What a curve is drawn with, for the channel of the same index (luminance, then R, G, B: the
/// X / Y / Z colours of the look, so they read on its surfaces).
fn color(channel: usize) -> Color32 {
    let p = crate::theme::palette();
    match channel {
        0 => p.text,
        i => p.axis[(i - 1).min(2)],
    }
}

/// Where the square of the node `id` was drawn last frame (the tests aim the mouse with it).
pub(super) fn square_id(id: NodeId) -> Id {
    Id::new(("composite-curve-square", id.0))
}

/// Where `point` (in `0..=1`, y up) is in `rect`.
fn to_screen(rect: Rect, point: [f32; 2]) -> Pos2 {
    pos2(
        rect.left() + point[0] * rect.width(),
        rect.bottom() - point[1] * rect.height(),
    )
}

/// The point `at` is in `rect`, clamped to the unit square.
fn from_screen(rect: Rect, at: Pos2) -> [f32; 2] {
    [
        ((at.x - rect.left()) / rect.width()).clamp(0.0, 1.0),
        ((rect.bottom() - at.y) / rect.height()).clamp(0.0, 1.0),
    ]
}

/// Index of the point of `curve` within [`PICK`] of `at`, the nearest one.
fn point_at(curve: &Curve, rect: Rect, at: Pos2) -> Option<usize> {
    curve
        .points
        .iter()
        .enumerate()
        .map(|(i, p)| (i, to_screen(rect, *p).distance(at)))
        .filter(|(_, d)| *d <= PICK)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// Adds a point at `p`, keeping the order; returns its index.
fn insert(curve: &mut Curve, p: [f32; 2]) -> usize {
    let i = curve.points.partition_point(|q| q[0] < p[0]);
    curve.points.insert(i, p);
    i
}

/// Moves point `i` to `p`, between its neighbours.
fn move_point(curve: &mut Curve, i: usize, p: [f32; 2]) {
    let low = if i == 0 {
        0.0
    } else {
        curve.points[i - 1][0] + MIN_POINT_GAP
    };
    let high = curve
        .points
        .get(i + 1)
        .map_or(1.0, |next| next[0] - MIN_POINT_GAP);
    curve.points[i] = [p[0].clamp(low, high.max(low)), p[1].clamp(0.0, 1.0)];
}

/// The controls of `kind`, which must be a curves node.
pub(super) fn edit(ui: &mut Ui, id: NodeId, kind: &mut NodeKind) {
    let NodeKind::Curves {
        master,
        red,
        green,
        blue,
    } = kind
    else {
        return;
    };
    let channel_id = Id::new(("composite-curve-channel", id.0));
    let mut channel: usize = ui.data(|d| d.get_temp(channel_id)).unwrap_or(0);
    ui.horizontal(|ui| {
        let labels = [
            CompositeText::ChannelMaster,
            CompositeText::ChannelRed,
            CompositeText::ChannelGreen,
            CompositeText::ChannelBlue,
        ];
        for (i, label) in labels.into_iter().enumerate() {
            let text = egui::RichText::new(strings::composite(label)).color(color(i));
            if ui.selectable_label(channel == i, text).clicked() {
                channel = i;
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(channel_id, channel));
    let curve = match channel {
        1 => red,
        2 => green,
        3 => blue,
        _ => master,
    };
    curve_square(ui, id, curve, color(channel));
    if ui
        .button(strings::composite(CompositeText::CurveReset))
        .clicked()
    {
        *curve = Curve::identity();
    }
}

/// The square for one curve.
fn curve_square(ui: &mut Ui, node: NodeId, curve: &mut Curve, color: Color32) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(SIDE), Sense::click_and_drag());
    let response = response.on_hover_text(strings::composite(CompositeText::CurveHint));
    let painter = ui.painter_at(rect.expand(HANDLE_R));
    painter.rect_filled(rect, 2, theme::bg_deep());
    for k in 1..4 {
        let t = k as f32 / 4.0;
        let grid = Stroke::new(1.0, theme::border());
        painter.line_segment([to_screen(rect, [t, 0.0]), to_screen(rect, [t, 1.0])], grid);
        painter.line_segment([to_screen(rect, [0.0, t]), to_screen(rect, [1.0, t])], grid);
    }
    painter.line_segment(
        [to_screen(rect, [0.0, 0.0]), to_screen(rect, [1.0, 1.0])],
        Stroke::new(1.0, theme::text_dim().gamma_multiply(0.5)),
    );
    painter.rect_stroke(
        rect,
        2,
        Stroke::new(1.0, theme::border()),
        StrokeKind::Inside,
    );

    ui.data_mut(|d| d.insert_temp(square_id(node), rect));
    let drag_id = square_id(node).with("dragged");
    let pointer = response.interact_pointer_pos();
    if response.drag_started()
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
    {
        let picked = point_at(curve, rect, origin)
            .unwrap_or_else(|| insert(curve, from_screen(rect, origin)));
        ui.data_mut(|d| d.insert_temp(drag_id, picked));
    }
    if response.dragged()
        && let (Some(at), Some(i)) = (pointer, ui.data(|d| d.get_temp::<usize>(drag_id)))
        && i < curve.points.len()
    {
        move_point(curve, i, from_screen(rect, at));
    }
    if response.drag_stopped() {
        ui.data_mut(|d| d.remove::<usize>(drag_id));
    }
    if let Some(at) = pointer {
        let under = point_at(curve, rect, at);
        if response.clicked() && under.is_none() {
            insert(curve, from_screen(rect, at));
        }
        // egui counts a third click as such whatever the spot of the one before: a quick click
        // elsewhere then a double-click here would otherwise not be one.
        let remove =
            response.double_clicked() || response.triple_clicked() || response.secondary_clicked();
        if remove && let Some(i) = under.filter(|_| curve.points.len() > 2) {
            curve.points.remove(i);
        }
    }

    let shown = curve.normalized();
    let line: Vec<Pos2> = (0..=SEGMENTS)
        .map(|k| {
            let x = k as f32 / SEGMENTS as f32;
            to_screen(rect, [x, shown.eval(x)])
        })
        .collect();
    painter.add(egui::Shape::line(line, Stroke::new(1.5, color)));
    let hover = response
        .hover_pos()
        .and_then(|at| point_at(curve, rect, at));
    let held: Option<usize> = ui.data(|d| d.get_temp(drag_id));
    for (i, p) in curve.points.iter().enumerate() {
        let lit = hover == Some(i) || held == Some(i);
        let fill = if lit { color } else { theme::bg_deep() };
        painter.circle(to_screen(rect, *p), HANDLE_R, fill, Stroke::new(1.5, color));
    }
}
