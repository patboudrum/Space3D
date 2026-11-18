//! The orientation of the mirror plane: "Free", its normal, and "Plane of object".

use glam::DVec3;
use space3d_core::{Axis, Transform};

use super::*;

fn only_mirror(stack: &[Modifier]) -> MirrorParams {
    let ModifierKind::Mirror(p) = stack[0].kind else {
        panic!("still a mirror")
    };
    p
}

fn free_mirror(normal: DVec3, offset: f64) -> Modifier {
    Modifier::new(ModifierKind::Mirror(MirrorParams {
        normal: Some(normal),
        offset,
        ..MirrorParams::default()
    }))
}

fn add_marker(h: &mut Harness, name: &str, at: DVec3) -> NodeId {
    let id = h.scene.allocate_id();
    let add = AddNode::new(id, name, NodeKind::Group).with_transform(Transform {
        translation: at,
        ..Transform::IDENTITY
    });
    h.history.execute(&mut h.scene, add).unwrap();
    id
}

/// Opens the axis list of card 0 and clicks the entry called `entry`.
fn choose_orientation(h: &mut Harness, entry: &str) -> Vec<EditRequest> {
    let combo = h.centre("axis-0");
    assert!(
        h.click(combo).is_empty(),
        "opening the list changes nothing"
    );
    h.frame(vec![]);
    let item = h.centre(entry);
    h.click(item)
}

/// Opens "Plane of object" and clicks the `axis` button of `target`.
fn plane_of(h: &mut Harness, target: NodeId, axis: Axis) -> Vec<EditRequest> {
    let button = h.centre("plane-0");
    assert!(h.click(button).is_empty());
    h.frame(vec![]);
    let item = h.centre(&format!("plane-0-{}-{}", target.raw(), axis.id()));
    h.click(item)
}

#[test]
fn choosing_free_keeps_the_current_axis_as_the_first_normal() {
    let mut h = Harness::cube(vec![Modifier::new(ModifierKind::Mirror(MirrorParams {
        axis: Axis::Y,
        ..MirrorParams::default()
    }))]);
    let p = only_mirror(&one_stack(&choose_orientation(&mut h, "free-0")));
    assert_eq!(p.normal, Some(DVec3::Y), "the plane does not move");
    assert_eq!(only_mirror(&h.stack()), p, "recorded: one step");
}

#[test]
fn choosing_an_axis_again_drops_the_free_normal() {
    let mut h = Harness::cube(vec![free_mirror(DVec3::new(1.0, 1.0, 0.0), 2.0)]);
    let p = only_mirror(&one_stack(&choose_orientation(&mut h, "axis-0-z")));
    assert_eq!((p.axis, p.normal, p.offset), (Axis::Z, None, 2.0));
}

#[test]
fn choosing_what_is_already_there_records_nothing() {
    let mut h = Harness::cube(vec![mirror()]);
    assert!(choose_orientation(&mut h, "axis-0-x").is_empty());
    let mut h = Harness::cube(vec![free_mirror(DVec3::new(1.0, 2.0, 0.0), 0.0)]);
    assert!(choose_orientation(&mut h, "free-0").is_empty());
    assert_eq!(h.stack().len(), 1);
}

#[test]
fn the_normal_row_only_exists_for_a_free_plane() {
    let mut h = Harness::cube(vec![mirror()]);
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(!h.panel.marks.iter().any(|(n, _)| n == "normal-x-0"));
    let mut h = Harness::cube(vec![free_mirror(DVec3::X, 0.0)]);
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(h.panel.marks.iter().any(|(n, _)| n == "normal-x-0"));
}

#[test]
fn a_normal_component_is_dragged_with_a_preview_and_recorded_once() {
    let mut h = Harness::cube(vec![free_mirror(DVec3::X, 0.0)]);
    let from = h.centre("normal-y-0");
    let to = from + Vec2::new(40.0, 0.0);
    let mut requests = h.frame(vec![Event::PointerMoved(from)]);
    requests.extend(h.frame(vec![press(from, true)]));
    let moved = h.frame(vec![Event::PointerMoved(to)]);
    assert!(!moved.is_empty());
    assert!(
        moved
            .iter()
            .all(|r| matches!(r, EditRequest::PreviewModifiers { .. })),
        "only previews while dragging: {moved:?}"
    );
    assert_eq!(only_mirror(&h.stack()).normal, Some(DVec3::X), "not yet");
    requests.extend(h.frame(vec![press(to, false)]));
    let n = only_mirror(&one_stack(&requests)).normal.unwrap();
    assert!(n.y > 0.0 && n.x == 1.0 && n.z == 0.0, "{n}");
}

#[test]
fn plane_of_object_takes_the_origin_and_the_chosen_axis() {
    let mut h = Harness::cube(vec![mirror()]);
    let wall = add_marker(&mut h, "Wall", DVec3::new(0.0, 5.0, 0.0));
    let p = only_mirror(&one_stack(&plane_of(&mut h, wall, Axis::Y)));
    assert_eq!(p.normal, Some(DVec3::Y));
    assert_eq!(p.offset, 5.0);
    assert_eq!(only_mirror(&h.stack()), p, "recorded: one step");
}

#[test]
fn plane_of_a_turned_object_is_oblique() {
    let mut h = Harness::cube(vec![mirror()]);
    let wall = add_marker(&mut h, "Wall", DVec3::new(3.0, 0.0, 0.0));
    let turn = Transform {
        translation: DVec3::new(3.0, 0.0, 0.0),
        rotation: glam::DQuat::from_rotation_z(std::f64::consts::FRAC_PI_4),
        ..Transform::IDENTITY
    };
    h.history
        .execute(&mut h.scene, space3d_core::SetTransform::new(wall, turn))
        .unwrap();
    let p = only_mirror(&one_stack(&plane_of(&mut h, wall, Axis::X)));
    let n = p.normal.unwrap();
    let side = std::f64::consts::FRAC_1_SQRT_2;
    assert!((n - DVec3::new(side, side, 0.0)).length() < 1e-12, "{n}");
    assert!((p.offset - 3.0 * side).abs() < 1e-12, "{}", p.offset);
}

#[test]
fn plane_of_the_object_it_is_already_on_records_nothing() {
    let mut h = Harness::cube(vec![free_mirror(DVec3::X, 0.0)]);
    let at_origin = add_marker(&mut h, "Here", DVec3::ZERO);
    assert!(plane_of(&mut h, at_origin, Axis::X).is_empty());
}

#[test]
fn center_on_object_measures_along_the_free_normal() {
    let mut h = Harness::cube(vec![free_mirror(DVec3::new(1.0, 2.0, 0.0), 0.0)]);
    let moon = add_marker(&mut h, "Moon", DVec3::new(2.0, 4.0, 9.0));
    let button = h.centre("center-0");
    h.click(button);
    h.frame(vec![]);
    let item = h.centre(&format!("center-0-{}", moon.raw()));
    let p = only_mirror(&one_stack(&h.click(item)));
    let expected = 10.0 / 5.0_f64.sqrt(); // (2, 4, 9) . (1, 2, 0) / |(1, 2, 0)|
    assert!((p.offset - expected).abs() < 1e-12, "{}", p.offset);
    assert_eq!(
        p.normal,
        Some(DVec3::new(1.0, 2.0, 0.0)),
        "orientation kept"
    );
}

#[test]
fn the_free_plane_rows_draw_in_both_languages() {
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        let mut h = Harness::cube(vec![free_mirror(DVec3::new(0.0, 0.6, 0.8), 1.0)]);
        for _ in 0..3 {
            assert!(h.frame(vec![]).is_empty(), "{language:?}");
        }
    }
    space3d_i18n::set_language(Language::En);
}

#[test]
fn a_zero_normal_keeps_the_last_direction() {
    use super::super::mirror::keep_direction;
    let before = DVec3::new(0.0, 1.0, 0.0);
    assert_eq!(keep_direction(before, DVec3::ZERO), before);
    assert_eq!(keep_direction(before, DVec3::splat(1e-4)), before);
    let after = DVec3::new(0.0, 0.01, 0.0);
    assert_eq!(
        keep_direction(before, after),
        after,
        "short but a direction"
    );
}
