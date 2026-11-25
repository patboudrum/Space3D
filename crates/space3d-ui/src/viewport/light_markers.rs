//! Light markers in the viewport: a light has no mesh, so each one is drawn as a small glyph at
//! its position (a sun with rays, a ball with a ring, a rectangle for an area light) with a line
//! showing where it shines. Clicking a glyph selects the light.

use egui::{Color32, Painter, Pos2, Rect, Stroke, vec2};
use glam::DVec3;
use space3d_core::{LightKind, NodeId, Scene};

use super::view::ViewportView;
use crate::scene_objects::{Preview, world_with_preview};
use crate::theme;

/// Radius of a marker, in points.
const RADIUS: f32 = 9.0;
/// Length of the line showing where a light shines, in points.
const AIM_LENGTH: f32 = 46.0;
/// How close (points) a click must be to a marker to select it.
const PICK_RADIUS: f32 = 13.0;

/// A light as the markers need it.
struct Marker {
    node: NodeId,
    kind: LightKind,
    colour: [f32; 3],
    position: DVec3,
    shine: DVec3,
}

fn markers(scene: &Scene, preview: Preview) -> Vec<Marker> {
    scene
        .lights()
        .into_iter()
        .filter_map(|(node, light)| {
            let world = world_with_preview(scene, node, preview)?;
            Some(Marker {
                node,
                kind: light.kind,
                colour: light.color,
                position: world.w_axis.truncate(),
                shine: (-world.z_axis.truncate()).normalize_or_zero(),
            })
        })
        .collect()
}

/// Draws every light of the scene; the selected one is highlighted.
pub(super) fn draw(
    painter: &Painter,
    view: &ViewportView,
    rect: Rect,
    scene: &Scene,
    preview: Preview,
    selection: Option<NodeId>,
) {
    let painter = painter.with_clip_rect(rect);
    for m in markers(scene, preview) {
        let Some(at) = view.project(m.position, rect) else {
            continue;
        };
        let selected = selection == Some(m.node);
        let [r, g, b] = m.colour.map(|c| (c.clamp(0.0, 1.0).sqrt() * 255.0) as u8);
        let fill = Color32::from_rgb(r.max(60), g.max(60), b.max(60));
        let line = if selected {
            theme::scene().accent
        } else {
            Color32::from_gray(210)
        };
        let stroke = Stroke::new(if selected { 2.0 } else { 1.3 }, line);
        // Where it shines: a segment of AIM_LENGTH points in the world, foreshortened by the view.
        let reach = view.world_size_of(m.position, rect, AIM_LENGTH);
        if let Some(tip) = view.project(m.position + m.shine * reach, rect)
            && tip.distance(at) > 1.0
        {
            painter.line_segment([at, tip], Stroke::new(1.0, line));
        }
        match m.kind {
            LightKind::Sun => {
                painter.circle_filled(at, RADIUS * 0.6, fill);
                for i in 0..8 {
                    let a = i as f32 * std::f32::consts::FRAC_PI_4;
                    let d = vec2(a.cos(), a.sin());
                    painter.line_segment([at + d * RADIUS * 0.85, at + d * RADIUS * 1.3], stroke);
                }
            }
            LightKind::Point => {
                painter.circle_filled(at, RADIUS * 0.6, fill);
                painter.circle_stroke(at, RADIUS, stroke);
            }
            LightKind::Area => {
                let half = vec2(RADIUS, RADIUS * 0.7);
                let r = Rect::from_center_size(at, half * 2.0);
                painter.rect_filled(r, 2.0, fill);
                painter.rect_stroke(r, 2.0, stroke, egui::StrokeKind::Outside);
            }
        }
    }
}

/// The light whose marker is within a few points of `pos`, the closest one.
pub(super) fn pick(
    scene: &Scene,
    preview: Preview,
    view: &ViewportView,
    rect: Rect,
    pos: Pos2,
) -> Option<NodeId> {
    markers(scene, preview)
        .into_iter()
        .filter_map(|m| {
            let at = view.project(m.position, rect)?;
            let d = at.distance(pos);
            (d <= PICK_RADIUS).then_some((d, m.node))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, node)| node)
}

#[cfg(test)]
mod tests {
    use egui::pos2;
    use glam::DVec3;
    use space3d_core::{AddNode, History, LightKind, LightParams, NodeKind, Transform};

    use super::*;
    use crate::viewport::view::test_view;

    fn scene_with(positions: &[DVec3]) -> (Scene, Vec<NodeId>) {
        let (mut scene, mut history) = (Scene::new(), History::default());
        let ids = positions
            .iter()
            .map(|&p| {
                let id = scene.allocate_id();
                let add = AddNode::new(id, "Lamp", NodeKind::Group)
                    .with_light(LightParams::new(LightKind::Point))
                    .with_transform(Transform::from_translation(p));
                history.execute(&mut scene, add).unwrap();
                id
            })
            .collect();
        (scene, ids)
    }

    fn rect() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0))
    }

    #[test]
    fn a_click_on_a_marker_picks_its_light_and_far_clicks_pick_nothing() {
        let (scene, ids) = scene_with(&[DVec3::ZERO]);
        let view = test_view();
        let centre = rect().center();
        let at = |dx: f32| pick(&scene, None, &view, rect(), centre + vec2(dx, 0.0));
        assert_eq!(at(0.0), Some(ids[0]));
        assert_eq!(at(PICK_RADIUS - 1.0), Some(ids[0]));
        assert_eq!(at(PICK_RADIUS + 20.0), None);
    }

    #[test]
    fn the_closest_of_two_overlapping_markers_wins_and_a_preview_moves_the_marker() {
        let (scene, ids) = scene_with(&[DVec3::ZERO, DVec3::new(0.2, 0.0, 0.0)]);
        let view = test_view();
        let first = view.project(DVec3::ZERO, rect()).unwrap();
        let second = view.project(DVec3::new(0.2, 0.0, 0.0), rect()).unwrap();
        assert!(first.distance(second) < PICK_RADIUS, "they overlap");
        assert_eq!(pick(&scene, None, &view, rect(), first), Some(ids[0]));
        assert_eq!(pick(&scene, None, &view, rect(), second), Some(ids[1]));
        // The first light is being dragged far away: its old place no longer picks it.
        let moved = Transform::from_translation(DVec3::new(3.0, 0.0, 0.0));
        let preview = Some((ids[0], moved));
        assert_eq!(pick(&scene, preview, &view, rect(), first), Some(ids[1]));
        let there = view.project(moved.translation, rect()).unwrap();
        assert_eq!(pick(&scene, preview, &view, rect(), there), Some(ids[0]));
    }

    #[test]
    fn a_light_behind_the_camera_cannot_be_picked() {
        let (scene, _) = scene_with(&[DVec3::new(0.0, 0.0, 20.0)]);
        let view = test_view();
        assert_eq!(pick(&scene, None, &view, rect(), rect().center()), None);
    }
}
