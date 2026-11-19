//! The mirror planes drawn in the viewport (ADR-0139): where the quad is, what it follows, when
//! nothing is drawn.

use egui::RawInput;
use glam::DVec3;
use space3d_core::{
    AddNode, Axis, History, MirrorParams, Modifier, ModifierKind, NodeId, NodeKind, PlaneLink,
    PrimitiveKind, Scene, SetModifiers, SetTransform, Transform,
};

use super::{Harness, test_view};
use crate::scene_objects::{ModifierPreview, Preview};
use crate::viewport::{ViewportContext, mirror_plane};

static NO_ELEMENTS: std::sync::LazyLock<space3d_core::ElementSelection> =
    std::sync::LazyLock::new(Default::default);

fn mirror(params: MirrorParams) -> Modifier {
    Modifier::new(ModifierKind::Mirror(params))
}

fn at(x: f64) -> Transform {
    Transform::from_translation(DVec3::new(x, 0.0, 0.0))
}

/// A cube (edge 2, at the origin) carrying `stack`, and a group `wall` standing at x = 5.
fn scene_with(stack: Vec<Modifier>) -> (Scene, NodeId, NodeId) {
    let mut scene = Scene::new();
    let mut history = History::default();
    let [cube, wall] = [(); 2].map(|()| scene.allocate_id());
    for (id, kind) in [
        (cube, NodeKind::Mesh(PrimitiveKind::Cube)),
        (wall, NodeKind::Group),
    ] {
        history
            .execute(&mut scene, AddNode::new(id, "n", kind))
            .unwrap();
    }
    history
        .execute(&mut scene, SetTransform::new(wall, at(5.0)))
        .unwrap();
    history
        .execute(&mut scene, SetModifiers::new(cube, stack))
        .unwrap();
    (scene, cube, wall)
}

fn context<'a>(
    scene: &'a Scene,
    selection: Option<NodeId>,
    (preview, modifier_preview): (Preview, &'a ModifierPreview),
) -> ViewportContext<'a> {
    ViewportContext {
        scene,
        selection,
        faces: &[],
        elements: &NO_ELEMENTS,
        mesh_preview: &None,
        modifier_preview,
        preview,
        view: Some(test_view()),
    }
}

fn quads_of(stack: Vec<Modifier>) -> Vec<[DVec3; 4]> {
    let (scene, cube, _) = scene_with(stack);
    mirror_plane::quads(&context(&scene, Some(cube), (None, &None)))
}

/// Half the side of the quad around the unit cube: the half-diagonal, with the margin.
fn half() -> f64 {
    3f64.sqrt() * 1.15
}

#[test]
fn an_axis_plane_is_a_quad_through_the_origin_around_the_box() {
    let [quad] = quads_of(vec![mirror(MirrorParams::default())])[..] else {
        panic!("one mirror, one quad");
    };
    for p in quad {
        assert!(p.x.abs() < 1e-12, "in the plane x = 0: {p}");
    }
    let centre = quad.iter().copied().sum::<DVec3>() / 4.0;
    assert!(centre.length() < 1e-12, "{centre}");
    // A square of side 2 * half, wound in order (every side as long as the first).
    for i in 0..4 {
        let side = (quad[(i + 1) % 4] - quad[i]).length();
        assert!((side - 2.0 * half()).abs() < 1e-9, "side {i}: {side}");
    }
}

#[test]
fn the_offset_moves_the_plane_and_centres_the_quad_on_the_box_projection() {
    let params = MirrorParams {
        axis: Axis::Y,
        offset: 3.0,
        ..MirrorParams::default()
    };
    let [quad] = quads_of(vec![mirror(params)])[..] else {
        panic!();
    };
    assert!(quad.iter().all(|p| (p.y - 3.0).abs() < 1e-12));
    let centre = quad.iter().copied().sum::<DVec3>() / 4.0;
    assert!(
        (centre - DVec3::new(0.0, 3.0, 0.0)).length() < 1e-12,
        "{centre}"
    );
}

#[test]
fn a_free_normal_of_any_length_gives_the_oblique_plane() {
    let params = MirrorParams {
        normal: Some(DVec3::new(2.0, 2.0, 0.0)),
        offset: 1.5,
        ..MirrorParams::default()
    };
    let [quad] = quads_of(vec![mirror(params)])[..] else {
        panic!();
    };
    let n = DVec3::new(1.0, 1.0, 0.0).normalize();
    for p in quad {
        assert!((n.dot(p) - 1.5).abs() < 1e-12, "{p}");
    }
}

#[test]
fn the_quad_goes_through_the_node_matrix() {
    let (scene, cube, _) = scene_with(vec![mirror(MirrorParams::default())]);
    let moved = Some((cube, at(2.0)));
    let [quad] = mirror_plane::quads(&context(&scene, Some(cube), (moved, &None)))[..] else {
        panic!();
    };
    assert!(quad.iter().all(|p| (p.x - 2.0).abs() < 1e-12), "{quad:?}");
}

#[test]
fn only_enabled_mirrors_of_the_selected_node_are_drawn() {
    let plain = mirror(MirrorParams::default());
    let off = Modifier {
        enabled: false,
        ..plain
    };
    let other = Modifier::new(ModifierKind::Array(Default::default()));
    assert!(quads_of(vec![]).is_empty());
    assert!(quads_of(vec![off, other]).is_empty());
    assert_eq!(quads_of(vec![plain, off, other, plain]).len(), 2);

    let (scene, _, wall) = scene_with(vec![plain]);
    assert!(mirror_plane::quads(&context(&scene, None, (None, &None))).is_empty());
    assert!(mirror_plane::quads(&context(&scene, Some(wall), (None, &None))).is_empty());
}

#[test]
fn a_degenerate_normal_in_a_live_edit_draws_nothing() {
    // The scene refuses to record such a normal; only a stack being edited can carry one.
    let (scene, cube, _) = scene_with(vec![mirror(MirrorParams::default())]);
    for normal in [DVec3::ZERO, DVec3::new(f64::NAN, 0.0, 0.0)] {
        let live = Some((
            cube,
            vec![mirror(MirrorParams {
                normal: Some(normal),
                ..MirrorParams::default()
            })],
        ));
        let ctx = context(&scene, Some(cube), (None, &live));
        assert!(mirror_plane::quads(&ctx).is_empty(), "{normal}");
    }
}

#[test]
fn a_linked_plane_follows_the_object_and_its_gizmo_drag() {
    let (_, _, wall) = scene_with(vec![]);
    let linked = mirror(MirrorParams {
        link: Some(PlaneLink {
            object: wall.raw(),
            axis: Axis::X,
        }),
        ..MirrorParams::default()
    });
    let (scene, cube, wall) = scene_with(vec![linked]);
    // The link is resolved at drawing time: the wall's own x, here 5.
    let [quad] = mirror_plane::quads(&context(&scene, Some(cube), (None, &None)))[..] else {
        panic!();
    };
    assert!(quad.iter().all(|p| (p.x - 5.0).abs() < 1e-9), "{quad:?}");
    // While the wall is dragged to x = 8 (nothing recorded yet) the quad is there already.
    let dragged = Some((wall, at(8.0)));
    let [quad] = mirror_plane::quads(&context(&scene, Some(cube), (dragged, &None)))[..] else {
        panic!();
    };
    assert!(quad.iter().all(|p| (p.x - 8.0).abs() < 1e-9), "{quad:?}");
    assert_eq!(scene.node(wall).unwrap().transform, at(5.0), "scene intact");
}

#[test]
fn a_dragged_parameter_replaces_the_recorded_stack() {
    let (scene, cube, wall) = scene_with(vec![mirror(MirrorParams::default())]);
    let live = Some((
        cube,
        vec![mirror(MirrorParams {
            offset: 4.0,
            ..MirrorParams::default()
        })],
    ));
    let [quad] = mirror_plane::quads(&context(&scene, Some(cube), (None, &live)))[..] else {
        panic!();
    };
    assert!(quad.iter().all(|p| (p.x - 4.0).abs() < 1e-12));
    // Another node's stack in preparation is not ours.
    let elsewhere = Some((wall, vec![]));
    assert_eq!(
        mirror_plane::quads(&context(&scene, Some(cube), (None, &elsewhere))).len(),
        1
    );
}

fn paint(ctx: &ViewportContext) -> Vec<egui::Shape> {
    let input = RawInput {
        screen_rect: Some(Harness::rect()),
        ..Default::default()
    };
    let mut output = egui::Context::default().run_ui(input, |ui| {
        mirror_plane::draw(ui.painter(), &test_view(), Harness::rect(), ctx);
    });
    output.textures_delta.clear();
    output.shapes.into_iter().map(|s| s.shape).collect()
}

#[test]
fn the_quad_is_painted_as_one_translucent_polygon_at_its_projection() {
    let (scene, cube, _) = scene_with(vec![mirror(MirrorParams::default())]);
    let shapes = paint(&context(&scene, Some(cube), (None, &None)));
    let [egui::Shape::Path(path)] = &shapes[..] else {
        panic!("one polygon: {shapes:?}");
    };
    assert_eq!(path.points.len(), 4);
    assert!(path.closed && path.fill.a() > 0 && path.fill.a() < 80);
    let expected = mirror_plane::quads(&context(&scene, Some(cube), (None, &None)))[0]
        .map(|p| test_view().project(p, Harness::rect()).unwrap());
    for (got, want) in path.points.iter().zip(expected) {
        assert!((*got - want).length() < 1e-3, "{got:?} vs {want:?}");
    }
    // Nothing without a mirror.
    let (plain, cube, _) = scene_with(vec![]);
    assert!(paint(&context(&plain, Some(cube), (None, &None))).is_empty());
}

#[test]
fn a_quad_with_a_corner_behind_the_camera_is_skipped() {
    // The camera sits at z = 10: a plane through z = 20 is behind it.
    let params = MirrorParams {
        axis: Axis::Z,
        offset: 20.0,
        ..MirrorParams::default()
    };
    let (scene, cube, _) = scene_with(vec![mirror(params)]);
    assert!(paint(&context(&scene, Some(cube), (None, &None))).is_empty());
}

#[test]
fn a_quad_with_only_some_corners_behind_the_camera_is_skipped_too() {
    // A plane tilted 45 degrees through the camera's own height: two corners in front, two behind.
    let params = MirrorParams {
        normal: Some(DVec3::new(0.0, 1.0, 1.0)),
        ..MirrorParams::default()
    };
    // (The scene would refuse to record this one on a cube: the stack is a live edit.)
    let (scene, cube, _) = scene_with(vec![mirror(MirrorParams::default())]);
    let live = Some((cube, vec![mirror(params)]));
    let moved = Some((
        cube,
        Transform::from_translation(DVec3::new(0.0, 0.0, 10.0)),
    ));
    let ctx = context(&scene, Some(cube), (moved, &live));
    let [quad] = mirror_plane::quads(&ctx)[..] else {
        panic!();
    };
    let behind = quad.iter().filter(|p| p.z > 10.0).count();
    assert_eq!(behind, 2, "{quad:?}");
    assert!(paint(&ctx).is_empty());
}

#[test]
fn a_quad_with_a_single_corner_behind_the_camera_is_skipped_too() {
    let params = MirrorParams {
        normal: Some(DVec3::ONE),
        ..MirrorParams::default()
    };
    let (scene, cube, _) = scene_with(vec![mirror(MirrorParams::default())]);
    let live = Some((cube, vec![mirror(params)]));
    let at_z = |z: f64| Some((cube, Transform::from_translation(DVec3::new(0.0, 0.0, z))));
    // Slide the node along Z until the camera's plane (z = 10) falls between the two highest corners.
    let mut heights: Vec<f64> = mirror_plane::quads(&context(&scene, Some(cube), (None, &live)))[0]
        .iter()
        .map(|p| p.z)
        .collect();
    heights.sort_by(f64::total_cmp);
    let shift = 10.0 - (heights[3] + heights[2]) / 2.0;
    let ctx = context(&scene, Some(cube), (at_z(shift), &live));
    let [quad] = mirror_plane::quads(&ctx)[..] else {
        panic!();
    };
    assert_eq!(quad.iter().filter(|p| p.z > 10.0).count(), 1, "{quad:?}");
    assert!(paint(&ctx).is_empty());
}
