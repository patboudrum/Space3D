//! The gradient node in the editor.

use egui::Vec2;
use space3d_compositor::{BlendMode, GradientShape, NodeKind};

use super::Rig;
use crate::composite_canvas::{addable, input_port, node_size, output_port};
use crate::composite_panel::CompositePanel;
use crate::strings::{self, CompositeText};

fn gradient(shape: GradientShape, mask: bool) -> NodeKind {
    let NodeKind::Gradient {
        angle,
        center,
        length,
        start,
        end,
        invert,
        ..
    } = NodeKind::gradient()
    else {
        unreachable!();
    };
    NodeKind::Gradient {
        shape,
        angle,
        center,
        length,
        start,
        end,
        mask,
        invert,
    }
}

#[test]
fn the_gradient_is_offered_has_no_input_port_and_is_named_in_both_languages() {
    let rig = Rig::new();
    let kind = NodeKind::gradient();
    assert!(addable(&rig.panel.graph).contains(&kind));
    assert_eq!(kind.input_count(), 0);
    for shape in GradientShape::ALL {
        let name = strings::gradient_shape(shape);
        assert!(
            !name.is_empty() && !name.starts_with("composite-"),
            "{shape:?}"
        );
    }
    for text in [
        CompositeText::GradientShape,
        CompositeText::GradientCenter,
        CompositeText::GradientLength,
        CompositeText::GradientStart,
        CompositeText::GradientEnd,
        CompositeText::GradientMask,
        CompositeText::GradientMaskHint,
    ] {
        let shown = strings::composite(text);
        assert!(
            !shown.is_empty() && !shown.starts_with("composite-"),
            "{text:?}"
        );
    }
    assert!(!strings::composite_node(&kind).starts_with("composite-"));
}

#[test]
fn the_box_is_as_tall_as_the_controls_it_shows() {
    use GradientShape::{Linear, Radial};
    let full = node_size(&gradient(Linear, false)).y;
    // A radial ramp has no angle, a mask has no colours.
    assert!(node_size(&gradient(Radial, false)).y < full);
    assert!(node_size(&gradient(Linear, true)).y < full);
    assert!(node_size(&gradient(Radial, true)).y < node_size(&gradient(Radial, false)).y);
    assert!(node_size(&gradient(Radial, true)).y > node_size(&NodeKind::Exposure { stops: 0.0 }).y);
}

#[test]
fn every_variant_draws_without_editing_the_graph() {
    let mut rig = Rig::new();
    let at = rig.panel.canvas.origin + Vec2::new(240.0, 10.0);
    let CompositePanel { graph, canvas, .. } = &mut rig.panel;
    canvas.add(graph, NodeKind::gradient(), at);
    let node = rig.panel.canvas.selected.unwrap();
    let revision = rig.panel.revision;
    for shape in GradientShape::ALL {
        for mask in [false, true] {
            rig.panel
                .graph
                .set_kind(node, gradient(shape, mask))
                .unwrap();
            rig.frame(vec![]);
            rig.frame(vec![]);
        }
    }
    assert_eq!(rig.panel.revision, revision);
}

#[test]
fn a_gradient_links_to_the_mix_mask_input_by_dragging_and_refuses_inputs() {
    let mut rig = Rig::new();
    let at = rig.panel.canvas.origin + Vec2::new(20.0, 150.0);
    let mix_at = rig.panel.canvas.origin + Vec2::new(400.0, 150.0);
    let CompositePanel { graph, canvas, .. } = &mut rig.panel;
    canvas.add(graph, gradient(GradientShape::Radial, true), at);
    let ramp = canvas.selected.unwrap();
    canvas.add(
        graph,
        NodeKind::Mix {
            mode: BlendMode::Mix,
            factor: 1.0,
        },
        mix_at,
    );
    let mix = canvas.selected.unwrap();
    rig.frame(vec![]);
    rig.frame(vec![]);
    let (from, to) = (output_port(rig.rect(ramp)), input_port(rig.rect(mix), 2));
    rig.drag(from, to);
    assert_eq!(rig.panel.graph.node(mix).unwrap().inputs[2], Some(ramp));
    assert!(rig.panel.graph.node(ramp).unwrap().inputs.is_empty());
}
