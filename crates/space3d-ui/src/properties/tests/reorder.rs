//! Drag-and-drop reordering of the modifier stack, driven by simulated pointer events.

use super::*;

fn three() -> Vec<Modifier> {
    vec![array(2), array(3), array(4)]
}

fn counts(stack: &[Modifier]) -> Vec<u32> {
    stack
        .iter()
        .map(|m| match &m.kind {
            ModifierKind::Array(p) => p.count,
            ModifierKind::Mirror(_) | ModifierKind::Boolean(_) => 0,
        })
        .collect()
}

/// Picks up the grip of card `from` and drags it in steps to height `y`; returns what the
/// frames asked for, the pointer position, and leaves the button down.
fn drag_to(h: &mut Harness, from: usize, y: f32) -> (Vec<EditRequest>, egui::Pos2) {
    let start = h.centre(&format!("grip-{from}"));
    let mut requests = h.frame(vec![Event::PointerMoved(start)]);
    requests.extend(h.frame(vec![press(start, true)]));
    let end = pos2(start.x, y);
    for step in 1..=8 {
        let at = start + (end - start) * (step as f32 / 8.0);
        requests.extend(h.frame(vec![Event::PointerMoved(at)]));
    }
    requests.extend(h.frame(vec![]));
    (requests, end)
}

fn card_y(h: &mut Harness, index: usize) -> f32 {
    h.centre(&format!("enabled-{index}")).y
}

#[test]
fn dragging_a_card_down_to_the_end_moves_it_in_one_undo_step() {
    let mut h = Harness::cube(three());
    let below = card_y(&mut h, 2) + 400.0;
    let (during, end) = drag_to(&mut h, 0, below);
    assert!(
        during.is_empty(),
        "nothing is sent while dragging: {during:?}"
    );
    assert_eq!(counts(&h.stack()), [2, 3, 4], "nothing recorded yet");
    let released = h.frame(vec![press(end, false)]);
    assert_eq!(counts(&one_stack(&released)), [3, 4, 2]);
    assert_eq!(counts(&h.stack()), [3, 4, 2]);
    assert_eq!(h.history.undo_len(), 3, "add node, set stack, one reorder");
    h.history.undo(&mut h.scene).unwrap();
    assert_eq!(counts(&h.stack()), [2, 3, 4], "one undo restores the order");
}

#[test]
fn dragging_the_last_card_above_the_first_puts_it_first() {
    let mut h = Harness::cube(three());
    let above = card_y(&mut h, 0) - 60.0;
    let (during, end) = drag_to(&mut h, 2, above);
    assert!(during.is_empty(), "{during:?}");
    let released = h.frame(vec![press(end, false)]);
    assert_eq!(counts(&one_stack(&released)), [4, 2, 3]);
}

#[test]
fn dropping_between_two_cards_inserts_there() {
    let mut h = Harness::cube(three());
    // Just above the header of card 2: past the middle of card 1, before the middle of card 2.
    let between = card_y(&mut h, 2) - 6.0;
    let (_, end) = drag_to(&mut h, 0, between);
    let released = h.frame(vec![press(end, false)]);
    assert_eq!(counts(&one_stack(&released)), [3, 2, 4]);
}

#[test]
fn dropping_a_card_back_on_its_own_place_sends_nothing() {
    let mut h = Harness::cube(three());
    let own = card_y(&mut h, 1);
    let (during, end) = drag_to(&mut h, 1, own + 4.0);
    assert!(during.is_empty());
    assert!(h.frame(vec![press(end, false)]).is_empty());
    assert_eq!(counts(&h.stack()), [2, 3, 4]);
}

#[test]
fn escape_cancels_the_drag() {
    let mut h = Harness::cube(three());
    let below = card_y(&mut h, 2) + 400.0;
    let (_, end) = drag_to(&mut h, 0, below);
    let escape = Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    assert!(h.frame(vec![escape]).is_empty());
    assert!(h.frame(vec![press(end, false)]).is_empty());
    assert_eq!(counts(&h.stack()), [2, 3, 4]);
    assert!(h.panel.reorder.is_none());
}

#[test]
fn a_plain_click_on_the_grip_changes_nothing() {
    let mut h = Harness::cube(three());
    let at = h.centre("grip-1");
    assert!(h.click(at).is_empty());
    assert!(h.panel.reorder.is_none());
    assert_eq!(counts(&h.stack()), [2, 3, 4]);
}

#[test]
fn a_forgotten_grab_is_never_applied_later() {
    let mut h = Harness::cube(three());
    let below = card_y(&mut h, 2) + 400.0;
    let (_, end) = drag_to(&mut h, 0, below);
    // The node is deselected mid-drag (the cards are not drawn), then the button comes up.
    h.selected = false;
    h.frame(vec![press(end, false)]);
    h.selected = true;
    assert!(h.frame(vec![]).is_empty());
    assert!(h.frame(vec![]).is_empty());
    assert_eq!(counts(&h.stack()), [2, 3, 4]);
}

#[test]
fn a_grab_of_another_node_is_dropped_even_with_the_button_down() {
    let mut h = Harness::cube(three());
    let other = h.scene.allocate_id();
    let empty = pos2(5.0, 890.0);
    h.frame(vec![Event::PointerMoved(empty)]);
    h.frame(vec![press(empty, true)]);
    h.panel.reorder = Some(crate::properties::reorder::Grab {
        node: other,
        from: 0,
    });
    h.frame(vec![]);
    assert!(h.panel.reorder.is_none());
}

#[test]
fn a_grab_with_the_button_up_is_forgotten() {
    let mut h = Harness::cube(three());
    h.panel.reorder = Some(crate::properties::reorder::Grab {
        node: h.node,
        from: 0,
    });
    assert!(h.frame(vec![]).is_empty());
    assert!(h.panel.reorder.is_none());
}

#[test]
fn the_grip_has_a_hint_in_both_languages() {
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        let text = strings::properties(PropText::DragReorder);
        assert!(
            !text.is_empty() && !text.starts_with("modifier-"),
            "{language:?}: {text}"
        );
    }
}
