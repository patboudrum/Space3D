//! Gizmo maths: hit testing and the transform produced by dragging each handle.

use egui::{Rect, pos2, vec2};
use glam::{DMat4, DQuat, DVec3};
use space3d_core::{NodeId, Transform};

use super::gizmo::{self, GizmoMode, Target};
use super::view::{ViewportView, test_view};

fn rect() -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))
}

fn target(local: Transform, parent_world: DMat4) -> Target {
    Target {
        faces: false,
        // A fake id: only used as an opaque label here.
        id: node_id(),
        local,
        world: parent_world * local.matrix(),
        parent_world,
    }
}

fn node_id() -> NodeId {
    let mut scene = space3d_core::Scene::new();
    scene.allocate_id()
}

/// Camera at (6, 5, 8) looking at the origin.
fn oblique_view() -> ViewportView {
    let eye = DVec3::new(6.0, 5.0, 8.0);
    let forward = -eye.normalize();
    let right = forward.cross(DVec3::Y).normalize();
    ViewportView {
        eye,
        right,
        up: right.cross(forward),
        forward,
        tan_half_fov: (22.5f64).to_radians().tan(),
    }
}

/// Presses on `axis`, drags the pointer by `delta` points and returns the resulting transform.
fn drag(mode: GizmoMode, t: &Target, axis: usize, delta: egui::Vec2, uniform: bool) -> Transform {
    // Rings seen exactly edge-on cannot be dragged, so rotation tests use an oblique camera.
    let view = if mode == GizmoMode::Rotate {
        oblique_view()
    } else {
        test_view()
    };
    let press = gizmo::handle_middle(&view, rect(), mode, t, axis);
    assert_eq!(
        gizmo::hit_test(&view, rect(), mode, t, press),
        Some(axis),
        "press must land on the handle"
    );
    let drag =
        gizmo::begin(&view, rect(), mode, t, axis, view.ray(press, rect())).expect("drag starts");
    gizmo::update(&drag, view.ray(press + delta, rect()), uniform).expect("drag resolves")
}

#[test]
fn only_the_handle_under_the_pointer_is_hit() {
    let view = test_view();
    let t = target(Transform::IDENTITY, DMat4::IDENTITY);
    let x_mid = gizmo::handle_middle(&view, rect(), GizmoMode::Move, &t, 0);
    assert_eq!(
        gizmo::hit_test(&view, rect(), GizmoMode::Move, &t, x_mid),
        Some(0)
    );
    assert_eq!(
        gizmo::hit_test(&view, rect(), GizmoMode::Move, &t, x_mid + vec2(0.0, 60.0)),
        None
    );
    assert_eq!(
        gizmo::hit_test(&view, rect(), GizmoMode::Move, &t, pos2(5.0, 5.0)),
        None
    );
}

#[test]
fn moving_along_x_changes_only_x_and_follows_the_pointer() {
    let t = target(
        Transform::from_translation(DVec3::new(1.0, 2.0, 3.0)),
        DMat4::IDENTITY,
    );
    let out = drag(GizmoMode::Move, &t, 0, vec2(60.0, 0.0), false);
    assert!(
        out.translation.x > 1.5,
        "moved right: {:?}",
        out.translation
    );
    assert!((out.translation.y - 2.0).abs() < 1e-9);
    assert!((out.translation.z - 3.0).abs() < 1e-9);
    let back = drag(GizmoMode::Move, &t, 0, vec2(-60.0, 0.0), false);
    assert!(
        back.translation.x < 0.5,
        "moved left: {:?}",
        back.translation
    );
}

#[test]
fn a_zero_length_drag_changes_nothing() {
    let start = Transform {
        translation: DVec3::new(1.0, 2.0, 3.0),
        rotation: DQuat::from_rotation_y(0.4),
        scale: DVec3::new(1.0, 2.0, 1.5),
    };
    let t = target(start, DMat4::IDENTITY);
    for mode in [GizmoMode::Move, GizmoMode::Rotate, GizmoMode::Scale] {
        let out = drag(mode, &t, 1, vec2(0.0, 0.0), false);
        assert!(
            (out.translation - start.translation).length() < 1e-6,
            "{mode:?}"
        );
        assert!(
            out.rotation.angle_between(start.rotation) < 1e-6,
            "{mode:?}"
        );
        assert!((out.scale - start.scale).length() < 1e-6, "{mode:?}");
    }
}

#[test]
fn move_is_expressed_in_the_parent_space() {
    // Parent rotated 90 degrees about Y and scaled by 2: a world X move of d is a local move
    // of d / 2 along the parent's inverse axes.
    let parent = DMat4::from_scale_rotation_translation(
        DVec3::splat(2.0),
        DQuat::from_rotation_y(std::f64::consts::FRAC_PI_2),
        DVec3::new(0.0, 0.0, 0.0),
    );
    let local = Transform::from_translation(DVec3::new(0.0, 0.0, 0.0));
    let t = target(local, parent);
    let out = drag(GizmoMode::Move, &t, 0, vec2(60.0, 0.0), false);
    let world_after = parent.transform_point3(out.translation);
    assert!(world_after.x > 0.5, "world x grew: {world_after:?}");
    assert!(world_after.y.abs() < 1e-6 && world_after.z.abs() < 1e-6);
}

#[test]
fn scaling_stretches_one_axis_or_all_when_uniform() {
    let t = target(Transform::IDENTITY, DMat4::IDENTITY);
    let one = drag(GizmoMode::Scale, &t, 0, vec2(50.0, 0.0), false);
    assert!(one.scale.x > 1.2, "{:?}", one.scale);
    assert_eq!(one.scale.y, 1.0);
    assert_eq!(one.scale.z, 1.0);
    let all = drag(GizmoMode::Scale, &t, 0, vec2(50.0, 0.0), true);
    assert!((all.scale.x - all.scale.y).abs() < 1e-12 && (all.scale.y - all.scale.z).abs() < 1e-12);
    assert!(all.scale.x > 1.2);
}

#[test]
fn scale_never_collapses_to_zero_or_flips() {
    let t = target(Transform::IDENTITY, DMat4::IDENTITY);
    let out = drag(GizmoMode::Scale, &t, 0, vec2(-2000.0, 0.0), false);
    assert!(out.scale.x > 0.0 && out.scale.x < 0.2, "{:?}", out.scale);
}

#[test]
fn rotating_turns_about_the_world_axis_only() {
    let t = target(Transform::IDENTITY, DMat4::IDENTITY);
    let out = drag(GizmoMode::Rotate, &t, 1, vec2(40.0, 0.0), false);
    let (axis, angle) = out.rotation.to_axis_angle();
    assert!(angle > 0.05, "rotated: {angle}");
    assert!(axis.dot(DVec3::Y).abs() > 0.999, "about Y: {axis:?}");
    assert_eq!(out.translation, DVec3::ZERO);
    assert_eq!(out.scale, DVec3::ONE);
}

#[test]
fn rotation_composes_with_the_existing_orientation_and_stays_unit() {
    let start = Transform {
        rotation: DQuat::from_rotation_x(0.8),
        ..Transform::IDENTITY
    };
    let t = target(start, DMat4::IDENTITY);
    let out = drag(GizmoMode::Rotate, &t, 2, vec2(0.0, 30.0), false);
    assert!((out.rotation.length() - 1.0).abs() < 1e-9);
    assert!(out.rotation.angle_between(start.rotation) > 0.02);
}

#[test]
fn a_handle_parallel_to_the_view_cannot_be_dragged() {
    // The Z axis points straight at the camera: its line cannot be resolved from the pointer.
    let view = test_view();
    let t = target(Transform::IDENTITY, DMat4::IDENTITY);
    let ray = view.ray(rect().center(), rect());
    assert!(gizmo::begin(&view, rect(), GizmoMode::Move, &t, 2, ray).is_none());
}

// --- Axis letters (colours alone must not tell the axes apart, E9.6g) ---

/// Texts and plate rectangles painted by one gizmo draw, in `mode`, with handle `lit` highlighted.
fn painted(mode: GizmoMode, lit: Option<usize>) -> (Vec<String>, Vec<egui::Rect>) {
    let ctx = egui::Context::default();
    let t = target(Transform::IDENTITY, DMat4::IDENTITY);
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        // Explicit contrast: the process-wide setting may be on while another test runs.
        gizmo::draw_with(
            ui.painter(),
            (&oblique_view(), rect()),
            (mode, &t),
            lit,
            false,
        );
    });
    output.textures_delta.clear();
    let mut texts = Vec::new();
    let mut plates = Vec::new();
    for s in &output.shapes {
        match &s.shape {
            egui::Shape::Text(t) => texts.push(t.galley.text().to_owned()),
            // Plates are outlined; the squares at the end of scale handles are not.
            egui::Shape::Rect(r) if !r.stroke.is_empty() => plates.push(r.rect),
            _ => {}
        }
    }
    (texts, plates)
}

#[test]
fn every_mode_writes_each_axis_letter_once() {
    for mode in [GizmoMode::Move, GizmoMode::Rotate, GizmoMode::Scale] {
        let (texts, _) = painted(mode, None);
        assert_eq!(texts, ["X", "Y", "Z"], "{mode:?}");
    }
}

#[test]
fn letters_stay_when_a_handle_is_lit_and_do_not_overlap() {
    for mode in [GizmoMode::Move, GizmoMode::Rotate, GizmoMode::Scale] {
        for lit in [None, Some(1)] {
            let (texts, plates) = painted(mode, lit);
            assert_eq!(texts.len(), 3, "{mode:?} lit {lit:?}");
            assert_eq!(
                plates.len(),
                3,
                "{mode:?} lit {lit:?}: one plate per letter"
            );
            for (i, a) in plates.iter().enumerate() {
                assert!(rect().contains_rect(*a), "{mode:?}: plate {i} is on screen");
                for b in &plates[i + 1..] {
                    assert!(
                        !a.intersects(*b),
                        "{mode:?}: plates overlap ({a:?} / {b:?})"
                    );
                }
            }
        }
    }
}

#[test]
fn an_arrow_letter_sits_beyond_its_tip_and_off_the_handle() {
    let view = oblique_view();
    let t = target(Transform::IDENTITY, DMat4::IDENTITY);
    for mode in [GizmoMode::Move, GizmoMode::Scale] {
        for axis in 0..3 {
            let at = gizmo::label_anchor(&view, rect(), mode, &t, axis).expect("in front");
            // The letter must not be where a press would grab the handle itself…
            let tip_hit = gizmo::hit_test(&view, rect(), mode, &t, at);
            assert_ne!(
                tip_hit,
                Some(axis),
                "{mode:?} {axis}: letter sits on its handle"
            );
            // …and it is farther from the pivot than the middle of the handle.
            let pivot = view.project(DVec3::ZERO, rect()).expect("in front");
            let mid = gizmo::handle_middle(&view, rect(), mode, &t, axis);
            assert!(
                (at - pivot).length() > (mid - pivot).length(),
                "{mode:?} {axis}: letter is past the middle of the handle"
            );
        }
    }
}

#[test]
fn ring_letters_are_on_their_own_ring_and_apart() {
    let view = oblique_view();
    let t = target(Transform::IDENTITY, DMat4::IDENTITY);
    let anchors: Vec<_> = (0..3)
        .map(|a| gizmo::label_anchor(&view, rect(), GizmoMode::Rotate, &t, a).expect("in front"))
        .collect();
    for a in 0..3 {
        assert_eq!(
            gizmo::hit_test(&view, rect(), GizmoMode::Rotate, &t, anchors[a]),
            Some(a),
            "the letter of ring {a} lies on ring {a}"
        );
        for b in a + 1..3 {
            assert!(
                (anchors[a] - anchors[b]).length() > 20.0,
                "{a} / {b} are apart"
            );
        }
    }
}

#[test]
fn a_handle_behind_the_camera_gets_no_letter() {
    // Camera inside the gizmo's range, looking away from it.
    let mut view = test_view();
    view.forward = DVec3::Z;
    let t = target(Transform::IDENTITY, DMat4::IDENTITY);
    for axis in 0..3 {
        assert_eq!(
            gizmo::label_anchor(&view, rect(), GizmoMode::Move, &t, axis),
            None
        );
    }
}

// --- Gizmo steps from the keyboard (E9.6h) ---

use super::gizmo::Handle;

fn step(mode: GizmoMode, t: &Target, handle: Handle, forward: bool, coarse: bool) -> Transform {
    gizmo::nudge(mode, t, handle, forward, coarse).expect("a step")
}

#[test]
fn a_move_step_is_a_fixed_distance_along_one_world_axis() {
    let t = target(
        Transform::from_translation(DVec3::new(1.0, 2.0, 3.0)),
        DMat4::IDENTITY,
    );
    let go = |axis, forward, coarse| step(GizmoMode::Move, &t, Handle::Axis(axis), forward, coarse);
    assert!((go(0, true, false).translation - DVec3::new(1.1, 2.0, 3.0)).length() < 1e-12);
    assert!((go(1, false, false).translation - DVec3::new(1.0, 1.9, 3.0)).length() < 1e-12);
    assert!((go(2, true, true).translation - DVec3::new(1.0, 2.0, 4.0)).length() < 1e-12);
    // Nothing else moves.
    let moved = go(0, true, false);
    assert_eq!(
        (moved.rotation, moved.scale),
        (t.local.rotation, t.local.scale)
    );
}

#[test]
fn a_move_step_is_in_world_units_whatever_the_parent() {
    // A parent scaled by 2 and turned a quarter around Y: a world step of 0.1 along X is 0.05 in
    // the child's own space, along the parent's -Z.
    let parent = DMat4::from_scale_rotation_translation(
        DVec3::splat(2.0),
        DQuat::from_rotation_y(std::f64::consts::FRAC_PI_2),
        DVec3::new(5.0, 0.0, 0.0),
    );
    let t = target(Transform::IDENTITY, parent);
    let out = step(GizmoMode::Move, &t, Handle::Axis(0), true, false);
    let world = parent.transform_point3(out.translation);
    assert!(
        (world - DVec3::new(5.1, 0.0, 0.0)).length() < 1e-9,
        "{world:?}"
    );
}

#[test]
fn a_rotate_step_turns_five_degrees_around_the_world_axis() {
    let start = Transform {
        rotation: DQuat::from_rotation_x(0.3),
        ..Transform::IDENTITY
    };
    let t = target(start, DMat4::IDENTITY);
    let out = step(GizmoMode::Rotate, &t, Handle::Axis(1), true, false);
    let expected = DQuat::from_rotation_y(5f64.to_radians()) * start.rotation;
    assert!(out.rotation.angle_between(expected) < 1e-9);
    let back = step(
        GizmoMode::Rotate,
        &target(out, DMat4::IDENTITY),
        Handle::Axis(1),
        false,
        false,
    );
    assert!(
        back.rotation.angle_between(start.rotation) < 1e-9,
        "a step back undoes it"
    );
    let big = step(GizmoMode::Rotate, &t, Handle::Axis(1), true, true);
    assert!((big.rotation.angle_between(start.rotation) - 45f64.to_radians()).abs() < 0.2);
    assert_eq!(out.translation, start.translation);
}

#[test]
fn a_scale_step_stretches_one_local_axis_or_all_of_them() {
    let start = Transform {
        scale: DVec3::new(1.0, 2.0, 3.0),
        ..Transform::IDENTITY
    };
    let t = target(start, DMat4::IDENTITY);
    let x = step(GizmoMode::Scale, &t, Handle::Axis(0), true, false);
    assert!((x.scale - DVec3::new(1.1, 2.0, 3.0)).length() < 1e-12);
    let all = step(GizmoMode::Scale, &t, Handle::Uniform, true, false);
    assert!((all.scale - start.scale * 1.1).length() < 1e-12);
    let back = step(
        GizmoMode::Scale,
        &target(all, DMat4::IDENTITY),
        Handle::Uniform,
        false,
        false,
    );
    assert!(
        (back.scale - start.scale).length() < 1e-12,
        "reciprocal factor"
    );
    let coarse = step(GizmoMode::Scale, &t, Handle::Axis(1), true, true);
    assert!((coarse.scale.y / 2.0 - 1.1f64.powi(5)).abs() < 1e-12);
    assert!(coarse.scale.y > x.scale.y);
}

#[test]
fn a_step_that_means_nothing_gives_none() {
    let t = target(Transform::IDENTITY, DMat4::IDENTITY);
    for mode in [GizmoMode::Move, GizmoMode::Rotate] {
        assert_eq!(
            gizmo::nudge(mode, &t, Handle::Uniform, true, false),
            None,
            "{mode:?}"
        );
    }
    assert_eq!(
        gizmo::nudge(GizmoMode::Move, &t, Handle::Axis(3), true, false),
        None
    );
}

/// Line and tip colours painted by one gizmo draw, in painting order.
fn colours(mode: GizmoMode, lit: Option<usize>, high_contrast: bool) -> Vec<egui::Color32> {
    let ctx = egui::Context::default();
    let t = target(Transform::IDENTITY, DMat4::IDENTITY);
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        gizmo::draw_with(
            ui.painter(),
            (&oblique_view(), rect()),
            (mode, &t),
            lit,
            high_contrast,
        );
    });
    output.textures_delta.clear();
    output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::LineSegment { stroke, .. } => Some(stroke.color),
            egui::Shape::Path(p) => Some(p.fill).filter(|c| *c != egui::Color32::TRANSPARENT),
            _ => None,
        })
        .collect()
}

#[test]
fn high_contrast_handles_are_light_axis_colours_over_a_dark_halo() {
    use crate::theme;
    for mode in [GizmoMode::Move, GizmoMode::Rotate, GizmoMode::Scale] {
        let normal = colours(mode, None, false);
        assert!(
            !normal.contains(&theme::GIZMO_HALO),
            "{mode:?}: no halo normally"
        );
        assert!(normal.contains(&theme::AXIS_X) && normal.contains(&theme::AXIS_Z));
        let high = colours(mode, None, true);
        for axis in 0..3 {
            let color = theme::axis_color_for(axis, true);
            assert!(high.contains(&color), "{mode:?} axis {axis}");
            assert!(!high.contains(&theme::axis_color_for(axis, false)));
        }
        assert!(high.contains(&theme::GIZMO_HALO), "{mode:?}: halo");
        // Every halo shape comes before the handles, so it is underneath.
        let first_handle = high.iter().position(|c| *c != theme::GIZMO_HALO).unwrap();
        assert!(
            high[first_handle..].iter().all(|c| *c != theme::GIZMO_HALO),
            "{mode:?}"
        );
    }
}
