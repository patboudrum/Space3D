//! The keyboard of the 3D view: Tab order, focus ring, camera keys and shortcuts without the
//! pointer.

use super::*;
use crate::strings;

fn key_with(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// A harness whose view was reached with Tab: no pointer is over it.
fn tabbed() -> Harness {
    let mut h = Harness::new();
    h.frame(vec![], Modifiers::NONE); // the widgets exist before Tab looks for one
    h.frame(vec![key(Key::Tab)], Modifiers::NONE);
    h.frame(vec![], Modifiers::NONE);
    h
}

fn focused(h: &Harness) -> Option<egui::Id> {
    h.egui.memory(|m| m.focused())
}

fn has_hint(h: &Harness) -> bool {
    h.texts.iter().any(|t| *t == strings::viewport_keys_hint())
}

#[test]
fn tab_gives_the_view_the_focus_and_shows_the_ring_and_the_keys() {
    let mut h = Harness::new();
    h.frame(vec![], Modifiers::NONE);
    assert!(focused(&h).is_none() && !has_hint(&h));
    h.frame(vec![key(Key::Tab)], Modifiers::NONE);
    h.frame(vec![], Modifiers::NONE);
    assert!(focused(&h).is_some(), "Tab reaches the view first");
    assert!(h.panel.keyboard_focus);
    assert!(has_hint(&h), "{:?}", h.texts);
}

#[test]
fn a_click_on_the_view_hides_the_ring() {
    let mut h = tabbed();
    h.click(pos2(20.0, 200.0));
    h.frame(vec![], Modifiers::NONE);
    assert!(!h.panel.keyboard_focus && !has_hint(&h));
}

#[test]
fn escape_ends_the_keyboard_focus() {
    let mut h = tabbed();
    h.frame(vec![key(Key::Escape)], Modifiers::NONE);
    h.frame(vec![], Modifiers::NONE);
    assert!(focused(&h).is_none() && !h.panel.keyboard_focus && !has_hint(&h));
}

#[test]
fn tab_leaves_the_view_for_the_next_widget() {
    let mut h = tabbed();
    let view = focused(&h);
    h.frame(vec![key(Key::Tab)], Modifiers::NONE);
    h.frame(vec![], Modifiers::NONE);
    assert_ne!(focused(&h), view, "Tab never traps the focus in the view");
    assert!(!h.panel.keyboard_focus);
}

#[test]
fn arrows_orbit_shift_arrows_pan_and_keep_the_focus() {
    let mut h = Harness::new();
    h.neighbour = true; // without the filter an arrow would move the focus to it
    h.frame(vec![], Modifiers::NONE);
    for _ in 0..6 {
        // The panel beside (its button, its handle) comes first in the Tab order.
        if h.panel.keyboard_focus {
            break;
        }
        h.frame(vec![key(Key::Tab)], Modifiers::NONE);
        h.frame(vec![], Modifiers::NONE);
    }
    assert!(h.panel.keyboard_focus);
    let view = focused(&h);
    let (orbit, _) = h.frame(vec![key(Key::ArrowRight)], Modifiers::NONE);
    h.frame(vec![], Modifiers::NONE);
    assert_eq!(focused(&h), view, "the neighbour is to the right");
    assert!(orbit.orbit[0] > 0.0 && orbit.orbit[1] == 0.0, "{orbit:?}");
    assert_eq!(orbit.pan, [0.0, 0.0]);
    let (orbit, _) = h.frame(vec![key(Key::ArrowUp)], Modifiers::NONE);
    assert!(orbit.orbit[1] < 0.0 && orbit.orbit[0] == 0.0, "{orbit:?}");
    let (pan, _) = h.frame(
        vec![key_with(Key::ArrowLeft, Modifiers::SHIFT)],
        Modifiers::SHIFT,
    );
    assert!(pan.pan[0] < 0.0 && pan.orbit == [0.0, 0.0], "{pan:?}");
    h.frame(vec![], Modifiers::NONE);
    assert_eq!(focused(&h), view, "arrows are the camera's, not the focus'");
}

#[test]
fn plus_minus_and_home_zoom_and_reset_without_the_pointer() {
    let mut h = tabbed();
    assert!(h.frame(vec![key(Key::Plus)], Modifiers::NONE).0.zoom > 0.0);
    assert!(h.frame(vec![key(Key::Minus)], Modifiers::NONE).0.zoom < 0.0);
    assert!(h.frame(vec![key(Key::Home)], Modifiers::NONE).0.reset);
}

#[test]
fn the_keymap_shortcuts_work_from_the_keyboard_focus() {
    let mut h = tabbed();
    h.frame(vec![key(Key::Num2)], Modifiers::NONE);
    assert_eq!(h.panel.select_mode(), SelectMode::Face);
    h.frame(vec![key(Key::E)], Modifiers::NONE);
    assert_eq!(h.panel.active_tool(), GizmoMode::Rotate);
}

#[test]
fn the_keyboard_is_not_the_views_without_focus_or_pointer() {
    let mut h = Harness::new();
    h.frame(vec![], Modifiers::NONE);
    let (frame, _) = h.frame(vec![key(Key::ArrowRight)], Modifiers::NONE);
    assert_eq!(frame.orbit, [0.0, 0.0]);
    h.frame(vec![key(Key::Num3)], Modifiers::NONE);
    assert_eq!(h.panel.select_mode(), SelectMode::Object);
}

#[test]
fn another_widget_with_the_focus_keeps_the_keys_from_the_view() {
    let mut h = tabbed();
    h.hover();
    h.egui
        .memory_mut(|m| m.request_focus(egui::Id::new("a text field")));
    let (frame, _) = h.frame(vec![key(Key::ArrowRight), key(Key::Num2)], Modifiers::NONE);
    assert_eq!(frame.orbit, [0.0, 0.0]);
    assert_eq!(h.panel.select_mode(), SelectMode::Object);
}

#[test]
fn the_view_has_an_accessible_name() {
    let mut h = Harness::new();
    h.egui.enable_accesskit();
    let input = RawInput {
        screen_rect: Some(Harness::rect()),
        ..Default::default()
    };
    let (scene, panel) = (&h.scene, &mut h.panel);
    let context = ViewportContext {
        scene,
        selection: None,
        faces: &[],
        elements: &Default::default(),
        mesh_preview: &None,
        modifier_preview: &None,
        preview: None,
        view: Some(test_view()),
    };
    let mut out = Vec::new();
    let mut output = h
        .egui
        .run_ui(input, |ui| panel.show(ui, &context, &mut out));
    output.textures_delta.clear();
    let update = output.platform_output.accesskit_update.expect("a tree");
    let name = strings::viewport_name();
    assert!(
        update
            .nodes
            .iter()
            .any(|(_, n)| n.label().is_some_and(|l| l.starts_with(name.as_str()))),
        "no node called {name}"
    );
}
