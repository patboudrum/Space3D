//! The rotation rows of the array card (radial arrays).

use super::*;
use crate::properties::array::full_circle_angle;

fn only_array(stack: &[Modifier]) -> ArrayParams {
    let ModifierKind::Array(p) = stack[0].kind else {
        panic!("still an array")
    };
    p
}

#[test]
fn the_circle_button_spreads_the_copies_over_a_full_turn() {
    for (count, angle) in [(6, 60.0), (4, 90.0), (3, 120.0)] {
        let mut h = Harness::cube(vec![array(count)]);
        let at = h.centre("circle-0");
        let requests = h.click(at);
        let p = only_array(&one_stack(&requests));
        assert_eq!(p.angle, angle, "{count} copies");
        assert_eq!(p.count, count, "only the angle changes");
        assert_eq!(h.stack().len(), 1, "one step, applied by the harness");
    }
    assert_eq!(full_circle_angle(0), 360.0, "a zero count cannot divide");
    assert_eq!(full_circle_angle(1), 360.0);
}

#[test]
fn the_circle_button_sends_nothing_when_the_angle_is_already_right() {
    let ring = Modifier::new(ModifierKind::Array(ArrayParams {
        count: 5,
        angle: 72.0,
        ..ArrayParams::default()
    }));
    let mut h = Harness::cube(vec![ring]);
    let at = h.centre("circle-0");
    assert!(h.click(at).is_empty());
}

#[test]
fn a_dragged_angle_is_previewed_and_recorded_once_on_release() {
    let mut h = Harness::cube(vec![array(4)]);
    let from = h.centre("angle-0");
    let mut requests = h.frame(vec![Event::PointerMoved(from)]);
    requests.extend(h.frame(vec![press(from, true)]));
    let mut previews = Vec::new();
    for dx in [10.0, 30.0] {
        let frame = h.frame(vec![Event::PointerMoved(from + Vec2::new(dx, 0.0))]);
        assert!(
            frame
                .iter()
                .all(|r| matches!(r, EditRequest::PreviewModifiers { .. })),
            "only previews while dragging: {frame:?}"
        );
        previews.extend(frame);
    }
    let Some(EditRequest::PreviewModifiers { modifiers, .. }) = previews.last() else {
        panic!("the drag is shown live")
    };
    assert!(only_array(modifiers).angle > 0.0);
    assert_eq!(only_array(&h.stack()).angle, 0.0, "nothing recorded yet");
    requests.extend(h.frame(vec![press(from + Vec2::new(30.0, 0.0), false)]));
    let p = only_array(&one_stack(&requests));
    assert!(p.angle > 0.0 && p.angle <= 360.0, "{}", p.angle);
}

#[test]
fn the_pivot_is_typed_on_the_card() {
    let mut h = Harness::cube(vec![array(4)]);
    let pivot = h.centre("pivot-z-0");
    h.click(pivot);
    h.frame(vec![Event::Text("2.5".into())]);
    let away = pos2(5.0, 690.0);
    let mut requests = h.frame(vec![Event::PointerMoved(away)]);
    requests.extend(h.frame(vec![press(away, true)]));
    requests.extend(h.frame(vec![press(away, false)]));
    requests.extend(h.frame(vec![]));
    let p = only_array(&one_stack(&requests));
    assert_eq!(p.pivot, glam::DVec3::new(0.0, 0.0, 2.5));
    assert_eq!(p.angle, 0.0);
}

#[test]
fn the_rotation_rows_draw_in_both_languages_and_a_disabled_card_stays_inert() {
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        let mut h = Harness::cube(vec![array(3)]);
        for _ in 0..3 {
            assert!(h.frame(vec![]).is_empty(), "{language:?}");
        }
    }
    space3d_i18n::set_language(Language::En);
    let off = Modifier {
        enabled: false,
        ..array(3)
    };
    let mut h = Harness::cube(vec![off]);
    let at = h.centre("circle-0");
    assert!(h.click(at).is_empty(), "a disabled card ignores the button");
}

#[test]
fn the_merge_checkbox_is_one_step_and_the_distance_follows_it() {
    let mut h = Harness::cube(vec![array(3)]);
    let at = h.centre("merge-0");
    let p = only_array(&one_stack(&h.click(at)));
    assert!(p.merge);
    assert_eq!(p.merge_distance, ArrayParams::default().merge_distance);
    assert!(only_array(&h.stack()).merge, "recorded");
    // The distance can now be dragged, with a live preview and one step on release.
    let from = h.centre("array-distance-0");
    let mut requests = h.frame(vec![Event::PointerMoved(from)]);
    requests.extend(h.frame(vec![press(from, true)]));
    let frame = h.frame(vec![Event::PointerMoved(from + Vec2::new(30.0, 0.0))]);
    assert!(
        !frame.is_empty()
            && frame
                .iter()
                .all(|r| matches!(r, EditRequest::PreviewModifiers { .. })),
        "{frame:?}"
    );
    requests.extend(h.frame(vec![press(from + Vec2::new(30.0, 0.0), false)]));
    let p = only_array(&one_stack(&requests));
    assert!(p.merge && p.merge_distance > 0.001, "{p:?}");
}

#[test]
fn the_distance_is_inert_while_merging_is_off() {
    let mut h = Harness::cube(vec![array(3)]);
    let from = h.centre("array-distance-0");
    let mut requests = h.frame(vec![Event::PointerMoved(from)]);
    requests.extend(h.frame(vec![press(from, true)]));
    requests.extend(h.frame(vec![Event::PointerMoved(from + Vec2::new(30.0, 0.0))]));
    requests.extend(h.frame(vec![press(from + Vec2::new(30.0, 0.0), false)]));
    assert!(requests.is_empty(), "{requests:?}");
    assert_eq!(only_array(&h.stack()), only_array(&[array(3)]));
}
