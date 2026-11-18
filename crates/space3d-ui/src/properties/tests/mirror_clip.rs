//! The "Clip" row of the mirror card.

use space3d_core::ClipSide;

use super::*;

fn only_mirror(stack: &[Modifier]) -> MirrorParams {
    let ModifierKind::Mirror(p) = stack[0].kind else {
        panic!("still a mirror")
    };
    p
}

fn mirror(clip: ClipSide) -> Modifier {
    Modifier::new(ModifierKind::Mirror(MirrorParams {
        clip,
        ..MirrorParams::default()
    }))
}

/// Opens the clip list of card 0 and clicks the entry called `entry`.
fn choose(h: &mut Harness, entry: &str) -> Vec<EditRequest> {
    let combo = h.centre("clip-0");
    assert!(
        h.click(combo).is_empty(),
        "opening the list changes nothing"
    );
    h.frame(vec![]);
    let item = h.centre(entry);
    h.click(item)
}

#[test]
fn each_side_is_one_undo_step() {
    for (entry, side) in [
        ("clip-0-positive", ClipSide::Positive),
        ("clip-0-negative", ClipSide::Negative),
    ] {
        let mut h = Harness::cube(vec![mirror(ClipSide::Off)]);
        let p = only_mirror(&one_stack(&choose(&mut h, entry)));
        assert_eq!(p.clip, side);
        assert_eq!(only_mirror(&h.stack()), p, "recorded");
    }
}

#[test]
fn going_back_to_none_clears_the_clip() {
    let mut h = Harness::cube(vec![mirror(ClipSide::Positive)]);
    let p = only_mirror(&one_stack(&choose(&mut h, "clip-0-off")));
    assert_eq!(p.clip, ClipSide::Off);
}

#[test]
fn choosing_what_is_already_there_records_nothing() {
    let mut h = Harness::cube(vec![mirror(ClipSide::Negative)]);
    assert!(choose(&mut h, "clip-0-negative").is_empty());
    assert_eq!(only_mirror(&h.stack()).clip, ClipSide::Negative);
}

#[test]
fn the_clip_does_not_touch_the_plane() {
    let mut h = Harness::cube(vec![Modifier::new(ModifierKind::Mirror(MirrorParams {
        offset: 0.75,
        axis: space3d_core::Axis::Y,
        ..MirrorParams::default()
    }))]);
    let p = only_mirror(&one_stack(&choose(&mut h, "clip-0-positive")));
    assert_eq!((p.axis, p.offset), (space3d_core::Axis::Y, 0.75));
}

#[test]
fn the_row_is_named_in_both_languages() {
    space3d_i18n::set_language(Language::En);
    assert_eq!(strings::properties(PropText::Clip), "Clip");
    assert_eq!(
        strings::properties(PropText::ClipPositive),
        "Keep the + side"
    );
    space3d_i18n::set_language(Language::Fr);
    assert_eq!(strings::properties(PropText::Clip), "Découpe");
    assert_eq!(
        strings::properties(PropText::ClipNegative),
        "Garder le côté −"
    );
    space3d_i18n::set_language(Language::En);
}
