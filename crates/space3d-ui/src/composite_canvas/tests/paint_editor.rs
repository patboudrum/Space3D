//! The painting node in the editor.

use space3d_compositor::{MAX_PAINT_FLATNESS, MAX_PAINT_RADIUS, NodeKind};

use super::Rig;
use crate::composite_canvas::{addable, node_size};
use crate::composite_panel::CompositePanel;
use crate::strings::{self, CompositeText};
use egui::Vec2;

#[test]
fn the_painting_is_offered_has_one_input_and_is_named_in_both_languages() {
    let rig = Rig::new();
    let kind = NodeKind::paint();
    assert!(addable(&rig.panel.graph).contains(&kind));
    assert_eq!(kind.input_count(), 1);
    for text in [
        CompositeText::PaintFlatness,
        CompositeText::PaintHint,
        CompositeText::PaintFlatnessHint,
    ] {
        let shown = strings::composite(text);
        assert!(
            !shown.is_empty() && !shown.starts_with("composite-"),
            "{text:?}"
        );
    }
    assert!(!strings::composite_node(&kind).starts_with("composite-"));
    // The default sits inside the ranges the sliders offer.
    let NodeKind::Paint {
        radius, flatness, ..
    } = kind
    else {
        unreachable!();
    };
    assert!((0.0..=MAX_PAINT_RADIUS).contains(&radius));
    assert!((0.0..=MAX_PAINT_FLATNESS).contains(&flatness));
}

#[test]
fn the_box_is_as_tall_as_its_three_settings() {
    // Three rows, like the grain and more than the vignette's two.
    assert_eq!(
        node_size(&NodeKind::paint()).y,
        node_size(&NodeKind::grain()).y
    );
    assert!(node_size(&NodeKind::paint()).y > node_size(&NodeKind::vignette()).y);
}

#[test]
fn drawing_it_does_not_edit_the_graph() {
    let mut rig = Rig::new();
    let at = rig.panel.canvas.origin + Vec2::new(240.0, 10.0);
    let CompositePanel { graph, canvas, .. } = &mut rig.panel;
    canvas.add(graph, NodeKind::paint(), at);
    let revision = rig.panel.revision;
    rig.frame(vec![]);
    rig.frame(vec![]);
    assert_eq!(rig.panel.revision, revision);
}
