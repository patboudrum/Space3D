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
