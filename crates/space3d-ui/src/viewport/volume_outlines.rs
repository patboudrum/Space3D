//! Outlines of the volumes of haze in the viewport: a volume has no mesh, so its unit shape (three
//! circles for a sphere, twelve edges for a box) is drawn through the node's world matrix, which
//! shows the placed, scaled and rotated medium. Clicking the outline selects the volume.

use egui::{Color32, Painter, Pos2, Rect, Stroke};
use glam::{DMat4, DVec3};
use space3d_core::{NodeId, Scene, VolumeParams, VolumeShape};

use super::view::ViewportView;
use crate::scene_objects::{Preview, world_with_preview};
use crate::theme;

/// Segments of each circle of a sphere's outline.
const CIRCLE_SEGMENTS: usize = 48;
/// How close (points) a click must be to an outline to select it.
const PICK_RADIUS: f32 = 6.0;

/// The segments of the unit shape of `shape`, in its local space.
fn local_segments(shape: VolumeShape) -> Vec<[DVec3; 2]> {
    match shape {
        VolumeShape::Sphere => {
            let ring = |at: fn(f64, f64) -> DVec3| -> Vec<[DVec3; 2]> {
                let point = |i: usize| {
                    let a = std::f64::consts::TAU * i as f64 / CIRCLE_SEGMENTS as f64;
                    at(a.cos(), a.sin())
                };
                (0..CIRCLE_SEGMENTS)
                    .map(|i| [point(i), point(i + 1)])
                    .collect()
            };
            [
                ring(|c, s| DVec3::new(c, s, 0.0)),
                ring(|c, s| DVec3::new(0.0, c, s)),
                ring(|c, s| DVec3::new(s, 0.0, c)),
            ]
            .concat()
        }
        VolumeShape::Box => {
            let corner = |i: usize| {
                let sign = |bit: usize| if i >> bit & 1 == 1 { 1.0 } else { -1.0 };
                DVec3::new(sign(0), sign(1), sign(2))
            };
            // Two corners share an edge when they differ by exactly one bit.
            (0..8)
                .flat_map(|a| (0..3).map(move |bit| (a, a ^ (1 << bit))))
                .filter(|(a, b)| a < b)
                .map(|(a, b)| [corner(a), corner(b)])
                .collect()
        }
    }
}

/// One volume as the outlines need it: its node, medium and the segments in the world.
struct Outline {
    node: NodeId,
    volume: VolumeParams,
    segments: Vec<[DVec3; 2]>,
}

fn outlines(scene: &Scene, preview: Preview) -> Vec<Outline> {
    scene
        .volumes()
        .into_iter()
        .filter_map(|(node, volume)| {
            let world: DMat4 = world_with_preview(scene, node, preview)?;
            let segments = local_segments(volume.shape)
                .into_iter()
                .map(|[a, b]| [world.transform_point3(a), world.transform_point3(b)])
                .collect();
            Some(Outline {
                node,
                volume,
                segments,
            })
        })
        .collect()
}

/// Draws the outline of every volume of the scene; the selected one is highlighted.
pub(super) fn draw(
    painter: &Painter,
    view: &ViewportView,
    rect: Rect,
    scene: &Scene,
    preview: Preview,
    selection: Option<NodeId>,
) {
    let painter = painter.with_clip_rect(rect);
    for outline in outlines(scene, preview) {
        let selected = selection == Some(outline.node);
        let [r, g, b] = outline
            .volume
            .color
            .map(|c| (c.clamp(0.0, 1.0).sqrt() * 255.0) as u8);
        let stroke = if selected {
            Stroke::new(1.8, theme::scene().accent)
        } else {
            Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(r.max(90), g.max(90), b.max(90), 170),
            )
        };
        for [a, b] in &outline.segments {
            if let (Some(a), Some(b)) = (view.project(*a, rect), view.project(*b, rect)) {
                painter.line_segment([a, b], stroke);
            }
        }
    }
}

/// Distance from `p` to the segment `a`-`b`.
fn distance_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    let t = if len2 > 0.0 {
        ((p - a).dot(ab) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    p.distance(a + ab * t)
}

/// The volume whose outline passes within a few points of `pos`, the closest one.
pub(super) fn pick(
    scene: &Scene,
    preview: Preview,
    view: &ViewportView,
    rect: Rect,
    pos: Pos2,
) -> Option<NodeId> {
    outlines(scene, preview)
        .into_iter()
        .filter_map(|o| {
            let nearest = o
                .segments
                .iter()
                .filter_map(|[a, b]| {
                    let (a, b) = (view.project(*a, rect)?, view.project(*b, rect)?);
                    Some(distance_to_segment(pos, a, b))
                })
                .min_by(f32::total_cmp)?;
            (nearest <= PICK_RADIUS).then_some((nearest, o.node))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, node)| node)
}

#[cfg(test)]
mod tests {
    use egui::{pos2, vec2};
    use space3d_core::{AddNode, History, NodeKind, Transform};

    use super::*;
    use crate::viewport::view::test_view;

    fn rect() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0))
    }

    fn scene_with(shape: VolumeShape, transform: Transform) -> (Scene, NodeId) {
        let (mut scene, mut history) = (Scene::new(), History::default());
        let id = scene.allocate_id();
        let add = AddNode::new(id, "Haze", NodeKind::Group)
            .with_volume(VolumeParams {
                shape,
                ..VolumeParams::default()
            })
            .with_transform(transform);
        history.execute(&mut scene, add).unwrap();
        (scene, id)
    }

    #[test]
    fn a_sphere_is_three_circles_and_a_box_twelve_unit_edges() {
        let sphere = local_segments(VolumeShape::Sphere);
        assert_eq!(sphere.len(), 3 * CIRCLE_SEGMENTS);
        assert!(
            sphere
                .iter()
                .flatten()
                .all(|p| (p.length() - 1.0).abs() < 1e-9)
        );
        let cube = local_segments(VolumeShape::Box);
        assert_eq!(cube.len(), 12);
        for [a, b] in &cube {
            assert!(a.abs().cmpeq(DVec3::ONE).all(), "{a}");
            assert!(((*b - *a).length() - 2.0).abs() < 1e-9, "an edge is 2 long");
        }
        let distinct: std::collections::HashSet<[i64; 6]> = cube
            .iter()
            .map(|[a, b]| [a.x, a.y, a.z, b.x, b.y, b.z].map(|v| v as i64))
            .collect();
        assert_eq!(distinct.len(), 12, "no edge twice");
    }

    #[test]
    fn the_outline_follows_the_nodes_scale_and_a_click_on_it_picks_the_volume() {
        let scale = Transform {
            scale: DVec3::new(2.0, 1.0, 1.0),
            ..Transform::IDENTITY
        };
        let (scene, id) = scene_with(VolumeShape::Sphere, scale);
        let view = test_view();
        let right = view.project(DVec3::new(2.0, 0.0, 0.0), rect()).unwrap();
        // On the unit circle, not on the stretched ellipse (and off the edge-on XZ circle).
        let inside = view.project(DVec3::new(0.8, 0.6, 0.0), rect()).unwrap();
        assert_eq!(pick(&scene, None, &view, rect(), right), Some(id));
        assert_eq!(
            pick(&scene, None, &view, rect(), inside),
            None,
            "the stretched sphere's outline is not the unit circle"
        );
        // The middle of the ball is off its outline (the edge-on circles cross the centre, so
        // look a little aside).
        let aside = view.project(DVec3::new(0.5, 0.3, 0.0), rect()).unwrap();
        assert_eq!(pick(&scene, None, &view, rect(), aside), None);
    }

    #[test]
    fn a_box_edge_picks_and_a_preview_moves_the_outline() {
        let (scene, id) = scene_with(VolumeShape::Box, Transform::IDENTITY);
        let view = test_view();
        let edge = view.project(DVec3::new(1.0, 1.0, 0.0), rect()).unwrap();
        assert_eq!(pick(&scene, None, &view, rect(), edge), Some(id));
        let moved = Transform::from_translation(DVec3::new(5.0, 0.0, 0.0));
        let preview = Some((id, moved));
        assert_eq!(pick(&scene, preview, &view, rect(), edge), None);
        let there = view.project(DVec3::new(6.0, 1.0, 0.0), rect()).unwrap();
        assert_eq!(pick(&scene, preview, &view, rect(), there), Some(id));
    }

    #[test]
    fn a_volume_behind_the_camera_cannot_be_picked() {
        let behind = Transform::from_translation(DVec3::new(0.0, 0.0, 30.0));
        let (scene, _) = scene_with(VolumeShape::Box, behind);
        let view = test_view();
        assert_eq!(pick(&scene, None, &view, rect(), rect().center()), None);
    }
}
