use egui_dock::{DockState, Node};

use super::*;
use crate::layout::Layouts;
use crate::workspace::{Workspace, default_layout};

fn fractions(dock: &DockState<Panel>) -> Vec<f32> {
    dock.iter_all_nodes()
        .filter_map(|(_, node)| match node {
            Node::Horizontal(split) | Node::Vertical(split) => Some(split.fraction),
            _ => None,
        })
        .collect()
}

fn close(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-4)
}

#[test]
fn a_narrow_first_side_grows_and_a_narrow_last_side_grows_too() {
    // Left panel: 20 % → 30 % at 150 %.
    assert!((scaled_fraction(0.2, 1.5) - 0.3).abs() < 1e-6);
    // Right panel: 22 % → 33 %, so the first child keeps 67 %.
    assert!((scaled_fraction(0.78, 1.5) - 0.67).abs() < 1e-6);
    // Smaller text gives room back.
    assert!((scaled_fraction(0.2, 0.8) - 0.16).abs() < 1e-6);
}

#[test]
fn growth_stops_at_the_cap_and_never_takes_back_a_wide_panel() {
    assert!((scaled_fraction(0.2, 2.0) - MAX_SIDE).abs() < 1e-6);
    assert!((scaled_fraction(0.8, 2.0) - (1.0 - MAX_SIDE)).abs() < 1e-6);
    // Already wider than the cap but still a side panel: not shrunk by growing text.
    let already = 0.35;
    assert!(scaled_fraction(already, 2.0) >= already - 1e-6);
    // Shrinking text never goes under the floor.
    assert!(scaled_fraction(0.06, 0.1) >= MIN_SIDE - 1e-6);
}

#[test]
fn balanced_splits_and_bad_numbers_are_left_alone() {
    assert_eq!(scaled_fraction(0.5, 2.0), 0.5);
    assert_eq!(scaled_fraction(0.55, 2.0), 0.55);
    assert_eq!(scaled_fraction(0.2, 1.0), 0.2);
    for bad in [f32::NAN, f32::INFINITY, 0.0, -1.0] {
        assert_eq!(scaled_fraction(0.2, bad), 0.2);
    }
    assert!(scaled_fraction(f32::NAN, 2.0).is_nan());
}

#[test]
fn every_default_workspace_with_side_panels_widens_and_comes_back() {
    for ws in Workspace::ALL {
        let base = default_layout(ws);
        let mut dock = default_layout(ws);
        scale_side_panels(&mut dock, 1.25);
        let wide = fractions(&dock);
        if ws == Workspace::Composite {
            // Its only split is balanced (55 / 45): no side panel to widen.
            assert_eq!(wide, fractions(&base));
        } else {
            assert_ne!(wide, fractions(&base), "{ws:?}: nothing changed");
        }
        // ×1.25 stays under every cap: going back restores the layout exactly.
        scale_side_panels(&mut dock, 1.0 / 1.25);
        assert!(close(&fractions(&dock), &fractions(&base)), "{ws:?}");
    }
}

#[test]
fn the_layouts_remember_the_scale_and_only_apply_changes() {
    let mut layouts = Layouts::default();
    let base = fractions(layouts.dock_mut(Workspace::Model));
    layouts.fit_text_scale(1.0);
    assert!(close(&fractions(layouts.dock_mut(Workspace::Model)), &base));

    layouts.fit_text_scale(1.5);
    let wide = fractions(layouts.dock_mut(Workspace::Model));
    assert_ne!(wide, base);
    // The same scale again changes nothing (no creeping growth at every frame).
    layouts.fit_text_scale(1.5);
    assert!(close(&fractions(layouts.dock_mut(Workspace::Model)), &wide));

    // Saved and read back: still sized for 1.5, so 1.5 is not applied a second time.
    let mut back = Layouts::from_json(&layouts.to_json()).unwrap();
    back.fit_text_scale(1.5);
    assert!(close(&fractions(back.dock_mut(Workspace::Model)), &wide));
    // Back to normal text: back to the original sizes.
    back.fit_text_scale(1.0);
    assert!(close(&fractions(back.dock_mut(Workspace::Model)), &base));
}

#[test]
fn a_reset_layout_is_sized_for_the_current_text() {
    let mut layouts = Layouts::default();
    layouts.fit_text_scale(1.5);
    layouts.reset(Workspace::Scene);
    let reset = fractions(layouts.dock_mut(Workspace::Scene));
    let mut expected = default_layout(Workspace::Scene);
    scale_side_panels(&mut expected, 1.5);
    assert!(close(&reset, &fractions(&expected)));
}

#[test]
fn a_layout_file_without_a_scale_counts_as_normal_text() {
    let mut layouts = Layouts::from_json(r#"{"version":1,"active":"Scene","layouts":{}}"#).unwrap();
    let base = fractions(layouts.dock_mut(Workspace::Scene));
    layouts.fit_text_scale(1.5);
    assert_ne!(fractions(layouts.dock_mut(Workspace::Scene)), base);
}
