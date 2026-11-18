//! The plane position of the mirror card and "Center on object".

use glam::DVec3;
use space3d_core::{Axis, Transform};

use super::*;

fn only_mirror(stack: &[Modifier]) -> MirrorParams {
    let ModifierKind::Mirror(p) = stack[0].kind else {
        panic!("still a mirror")
    };
    p
}

fn mirror_on(axis: Axis) -> Modifier {
    Modifier::new(ModifierKind::Mirror(MirrorParams {
        axis,
        ..MirrorParams::default()
    }))
}

/// Adds an empty object called `name` at `at` (world space, no parent).
fn add_marker(h: &mut Harness, name: &str, at: DVec3) -> NodeId {
    let id = h.scene.allocate_id();
    let add = AddNode::new(id, name, NodeKind::Group).with_transform(Transform {
        translation: at,
        ..Transform::IDENTITY
    });
    h.history.execute(&mut h.scene, add).unwrap();
    id
}

/// Opens the "Center on object" menu of card 0 and clicks the entry for `target`.
fn center_on(h: &mut Harness, target: NodeId) -> Vec<EditRequest> {
    let button = h.centre("center-0");
    assert!(
        h.click(button).is_empty(),
        "opening the menu changes nothing"
    );
    h.frame(vec![]);
    let item = h.centre(&format!("center-0-{}", target.raw()));
    h.click(item)
}

#[test]
fn the_plane_position_is_dragged_with_a_preview_and_recorded_once() {
    let mut h = Harness::cube(vec![mirror()]);
    let from = h.centre("offset-0");
    let mut requests = h.frame(vec![Event::PointerMoved(from)]);
    requests.extend(h.frame(vec![press(from, true)]));
    let moved = h.frame(vec![Event::PointerMoved(from + Vec2::new(40.0, 0.0))]);
    assert!(
        moved
            .iter()
            .all(|r| matches!(r, EditRequest::PreviewModifiers { .. })),
        "only previews while dragging: {moved:?}"
    );
    assert!(!moved.is_empty());
    assert_eq!(only_mirror(&h.stack()).offset, 0.0, "nothing recorded yet");
    requests.extend(h.frame(vec![press(from + Vec2::new(40.0, 0.0), false)]));
    let p = only_mirror(&one_stack(&requests));
    assert!(p.offset > 0.0, "{}", p.offset);
    assert_eq!(p.axis, Axis::X);
}

#[test]
fn center_on_object_takes_the_other_objects_coordinate_along_the_axis() {
    for (axis, expected) in [(Axis::X, 2.0), (Axis::Y, 5.0), (Axis::Z, -7.0)] {
        let mut h = Harness::cube(vec![mirror_on(axis)]);
        let moon = add_marker(&mut h, "Moon", DVec3::new(2.0, 5.0, -7.0));
        let requests = center_on(&mut h, moon);
        let p = only_mirror(&one_stack(&requests));
        assert_eq!(p.offset, expected, "{axis:?}");
        assert_eq!(p.axis, axis, "only the position changes");
        assert_eq!(
            only_mirror(&h.stack()).offset,
            expected,
            "recorded: one step"
        );
    }
}

#[test]
fn center_on_object_works_in_the_mirrored_objects_own_space() {
    let mut h = Harness::cube(vec![mirror_on(Axis::X)]);
    let cube = h.node;
    let shifted = Transform {
        translation: DVec3::new(10.0, 0.0, 0.0),
        scale: DVec3::splat(2.0),
        ..Transform::IDENTITY
    };
    h.history
        .execute(&mut h.scene, space3d_core::SetTransform::new(cube, shifted))
        .unwrap();
    let moon = add_marker(&mut h, "Moon", DVec3::new(14.0, 0.0, 0.0));
    let p = only_mirror(&one_stack(&center_on(&mut h, moon)));
    assert_eq!(p.offset, 2.0, "(14 - 10) / 2 in the cube's local units");
}

#[test]
fn choosing_the_object_the_plane_is_already_on_records_nothing() {
    let mut h = Harness::cube(vec![mirror()]);
    let moon = add_marker(&mut h, "Moon", DVec3::ZERO);
    assert!(center_on(&mut h, moon).is_empty());
    assert_eq!(h.stack(), vec![mirror()]);
}

#[test]
fn namesakes_are_listed_apart_and_the_object_itself_is_not() {
    let mut h = Harness::cube(vec![mirror()]);
    let first = add_marker(&mut h, "Moon", DVec3::new(1.0, 0.0, 0.0));
    let second = add_marker(&mut h, "Moon", DVec3::new(3.0, 0.0, 0.0));
    let button = h.centre("center-0");
    h.click(button);
    h.frame(vec![]);
    h.frame(vec![]);
    let names: Vec<_> = h.panel.marks.iter().map(|(n, _)| n.clone()).collect();
    assert!(names.contains(&format!("center-0-{}", first.raw())));
    assert!(names.contains(&format!("center-0-{}", second.raw())));
    assert!(
        !names.contains(&format!("center-0-{}", h.node.raw())),
        "{names:?}"
    );
    let item = h.rect(&format!("center-0-{}", second.raw())).center();
    let p = only_mirror(&one_stack(&h.click(item)));
    assert_eq!(p.offset, 3.0, "the second namesake, not the first");
}

#[test]
fn only_namesakes_get_an_id_in_their_label() {
    let mut h = Harness::cube(vec![mirror()]);
    let first = add_marker(&mut h, "Moon", DVec3::X);
    let second = add_marker(&mut h, "Moon", DVec3::Y);
    let sun = add_marker(&mut h, "Sun", DVec3::Z);
    let labels = super::super::mirror::other_objects(&h.scene, h.node);
    assert_eq!(
        labels,
        vec![
            (first, format!("Moon #{}", first.raw())),
            (second, format!("Moon #{}", second.raw())),
            (sun, "Sun".to_owned()),
        ]
    );
}

#[test]
fn the_plane_row_draws_in_both_languages_and_a_disabled_card_stays_inert() {
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        let mut h = Harness::cube(vec![mirror()]);
        for _ in 0..3 {
            assert!(h.frame(vec![]).is_empty(), "{language:?}");
        }
    }
    space3d_i18n::set_language(Language::En);
    let off = Modifier {
        enabled: false,
        ..mirror()
    };
    let mut h = Harness::cube(vec![off]);
    let at = h.centre("center-0");
    assert!(h.click(at).is_empty(), "a disabled card ignores the menu");
}
