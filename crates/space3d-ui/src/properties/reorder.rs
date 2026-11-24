//! Drag-and-drop reordering of the modifier stack: the grip on each card, the drop slot under
//! the pointer, and the insertion line drawn while dragging.
//!
//! Nothing is recorded while dragging; the move is sent once, on release, as one
//! `SetModifiers` (one undo step). Escape, or a release outside any slot, cancels.

use egui::{Color32, Key, Rect, Response, Sense, Stroke, Ui, pos2, vec2};
use space3d_core::{Modifier, NodeId};

use crate::theme;

/// The card being dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Grab {
    /// Node whose stack is being reordered.
    pub(super) node: NodeId,
    /// Position of the card in the stack when it was picked up.
    pub(super) from: usize,
}

/// The grip (two columns of dots) at the left of a card header.
pub(super) fn grip(ui: &mut Ui) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(14.0, 18.0), Sense::drag());
    let color = ui.style().interact(&response).fg_stroke.color;
    let c = rect.center();
    for column in [-2.5_f32, 2.5] {
        for row in [-5.0_f32, 0.0, 5.0] {
            ui.painter()
                .circle_filled(pos2(c.x + column, c.y + row), 1.2, color);
        }
    }
    if response.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    response
}

/// The slot (0 = before the first card, `len` = after the last) a pointer at height `y` drops
/// into: the number of cards whose middle is above it.
pub(super) fn drop_slot(cards: &[Rect], y: f32) -> usize {
    cards.iter().filter(|r| r.center().y < y).count()
}

/// Where the card `from` ends up when dropped into `slot`; `None` when it would not move.
pub(super) fn destination(from: usize, slot: usize, len: usize) -> Option<usize> {
    let to = if slot > from { slot - 1 } else { slot };
    (from < len && to < len && to != from).then_some(to)
}

/// Moves the card `from` into `slot`; whether the order changed.
pub(super) fn moved(stack: &mut Vec<Modifier>, from: usize, slot: usize) -> bool {
    let Some(to) = destination(from, slot, stack.len()) else {
        return false;
    };
    let card = stack.remove(from);
    stack.insert(to, card);
    true
}

/// Follows the drag for one frame. While it goes on, dims the picked card and draws the
/// insertion line; on release returns `(from, slot)` to apply. `cards` are the card rectangles
/// of this frame.
pub(super) fn track(
    ui: &Ui,
    grab: &mut Option<Grab>,
    node: NodeId,
    cards: &[Rect],
) -> Option<(usize, usize)> {
    let current = (*grab)?;
    let (released, down, escape, pointer) = ui.input(|i| {
        (
            i.pointer.any_released(),
            i.pointer.any_down(),
            i.key_pressed(Key::Escape),
            i.pointer.latest_pos(),
        )
    });
    // A stale grab (other node, shorter stack, button already up) is forgotten, never applied.
    if current.node != node || current.from >= cards.len() || escape || !(down || released) {
        *grab = None;
        return None;
    }
    if released {
        *grab = None;
        return pointer.map(|p| (current.from, drop_slot(cards, p.y)));
    }
    let pointer = pointer?;
    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    ui.painter()
        .rect_filled(cards[current.from], 4, Color32::from_black_alpha(110));
    let slot = drop_slot(cards, pointer.y);
    if destination(current.from, slot, cards.len()).is_some() {
        let y = match cards.get(slot) {
            Some(card) => card.top() - 2.0,
            None => cards[cards.len() - 1].bottom() + 2.0,
        };
        let span = cards[0].x_range();
        ui.painter()
            .hline(span, y, Stroke::new(2.0, theme::accent()));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use space3d_core::{ArrayParams, MirrorParams, ModifierKind};

    fn cards(n: usize) -> Vec<Rect> {
        (0..n)
            .map(|i| {
                let top = i as f32 * 100.0;
                Rect::from_min_max(pos2(0.0, top), pos2(200.0, top + 90.0))
            })
            .collect()
    }

    #[test]
    fn the_slot_is_the_number_of_cards_above_the_pointer() {
        let c = cards(3); // middles at 45, 145, 245
        assert_eq!(drop_slot(&c, -10.0), 0);
        assert_eq!(drop_slot(&c, 44.0), 0);
        assert_eq!(drop_slot(&c, 46.0), 1);
        assert_eq!(drop_slot(&c, 200.0), 2);
        assert_eq!(drop_slot(&c, 900.0), 3);
        assert_eq!(drop_slot(&[], 5.0), 0);
    }

    #[test]
    fn a_card_dropped_next_to_itself_does_not_move() {
        assert_eq!(destination(1, 1, 3), None, "just above itself");
        assert_eq!(destination(1, 2, 3), None, "just below itself");
        assert_eq!(destination(0, 0, 3), None);
        assert_eq!(destination(2, 3, 3), None);
        assert_eq!(destination(0, 3, 3), Some(2), "to the end");
        assert_eq!(destination(2, 0, 3), Some(0), "to the start");
        assert_eq!(destination(0, 2, 3), Some(1));
        assert_eq!(destination(3, 0, 3), None, "unknown card");
        assert_eq!(destination(0, 9, 3), None, "slot past the end");
    }

    #[test]
    fn moving_a_card_keeps_the_others_in_order() {
        let tag = |n: u32| {
            Modifier::new(ModifierKind::Array(ArrayParams {
                count: n,
                ..ArrayParams::default()
            }))
        };
        let counts = |s: &[Modifier]| -> Vec<u32> {
            s.iter()
                .map(|m| match &m.kind {
                    ModifierKind::Array(p) => p.count,
                    ModifierKind::Mirror(_) | ModifierKind::Boolean(_) => 0,
                })
                .collect()
        };
        let mut stack = vec![tag(1), tag(2), tag(3), tag(4)];
        assert!(moved(&mut stack, 0, 3));
        assert_eq!(counts(&stack), [2, 3, 1, 4]);
        assert!(moved(&mut stack, 3, 0));
        assert_eq!(counts(&stack), [4, 2, 3, 1]);
        assert!(!moved(&mut stack, 1, 2));
        assert!(!moved(&mut stack, 1, 1));
        assert_eq!(counts(&stack), [4, 2, 3, 1], "no-ops leave the order alone");
        let mut mixed = vec![Modifier::new(ModifierKind::Mirror(MirrorParams::default()))];
        assert!(!moved(&mut mixed, 0, 1));
    }
}
