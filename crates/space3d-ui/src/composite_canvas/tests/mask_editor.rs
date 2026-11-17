//! The identifier mask and the mix's mask input in the editor.

use egui::{Pos2, Vec2};
use space3d_compositor::{BlendMode, NodeKind};
use space3d_core::{AddNode, History, NodeId, NodeKind as SceneKind, PrimitiveKind, Scene};

use super::Rig;
use crate::composite_canvas::{addable, input_port, node_size, output_port};
use crate::composite_panel::{CompositePanel, object_id};

fn scene_of(names: &[&str]) -> (Scene, Vec<NodeId>) {
    let mut scene = Scene::new();
    let mut ids = Vec::new();
    for name in names {
        let id = scene.allocate_id();
        History::default()
            .execute(
                &mut scene,
                AddNode::new(id, *name, SceneKind::Mesh(PrimitiveKind::Cube)),
            )
            .unwrap();
        ids.push(id);
    }
    (scene, ids)
}

#[test]
fn the_mask_is_offered_and_the_mix_has_a_third_port_inside_its_box() {
    let rig = Rig::new();
    let mask = NodeKind::id_mask(1);
    assert!(addable(&rig.panel.graph).contains(&mask));
    assert!(!crate::strings::composite_node(&mask).is_empty());
    assert_eq!(mask.input_count(), 1);
    let mix = NodeKind::Mix {
        mode: BlendMode::Mix,
        factor: 1.0,
    };
    assert_eq!(mix.input_count(), 3);
    // The box is tall enough for the three ports and for the line naming the third.
    let size = node_size(&mix);
    let rect = egui::Rect::from_min_size(Pos2::ZERO, size);
    assert!(input_port(rect, 2).y < rect.bottom());
    assert!(size.y > node_size(&NodeKind::Exposure { stops: 0.0 }).y);
    // Every blend mode has a name in both languages' table (not a bare key).
    for mode in BlendMode::ALL {
        let name = crate::strings::blend_mode(mode);
        assert!(
            !name.is_empty() && !name.starts_with("composite-"),
            "{mode:?}"
        );
    }
}

#[test]
fn a_mask_node_links_to_the_mix_mask_input_by_dragging() {
    let mut rig = Rig::new();
    let at = rig.panel.canvas.origin + Vec2::new(20.0, 150.0);
    let mix_at = rig.panel.canvas.origin + Vec2::new(400.0, 150.0);
    let CompositePanel { graph, canvas, .. } = &mut rig.panel;
    canvas.add(graph, NodeKind::id_mask(2), at);
    let mask = canvas.selected.unwrap();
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
    let (from, to) = (output_port(rig.rect(mask)), input_port(rig.rect(mix), 2));
    rig.drag(from, to);
    assert_eq!(rig.panel.graph.node(mix).unwrap().inputs[2], Some(mask));
    assert_eq!(rig.panel.graph.node(mix).unwrap().inputs[0], None);
}

#[test]
fn the_scene_is_walked_for_objects_only_when_the_graph_has_a_mask() {
    let (scene, ids) = scene_of(&["Cube", "Tower"]);
    let mut panel = CompositePanel::default();
    panel.set_objects(&scene);
    assert!(panel.canvas.objects.is_empty(), "no mask: no walk");
    panel.graph.add(NodeKind::id_mask(1));
    panel.set_objects(&scene);
    let expected: Vec<(u32, String)> = ids
        .iter()
        .zip(["Cube", "Tower"])
        .map(|(id, name)| (object_id(*id), name.to_owned()))
        .collect();
    assert_eq!(panel.canvas.objects, expected);
    // An identifier is never 0 (the sky) and never repeats.
    assert!(expected.iter().all(|(id, _)| *id > 0));
    assert_ne!(expected[0].0, expected[1].0);
}

#[test]
fn a_mask_draws_with_and_without_a_matching_object_and_does_not_edit_by_itself() {
    let (scene, ids) = scene_of(&["Cube"]);
    let mut rig = Rig::new();
    let at = rig.panel.canvas.origin + Vec2::new(240.0, 10.0);
    let CompositePanel { graph, canvas, .. } = &mut rig.panel;
    canvas.add(graph, NodeKind::id_mask(object_id(ids[0])), at);
    rig.panel.set_objects(&scene);
    let revision = rig.panel.revision;
    for _ in 0..3 {
        rig.frame(vec![]);
    }
    // An identifier the scene does not know (a deleted object) still draws.
    let mask = rig.panel.canvas.selected.unwrap();
    rig.panel
        .graph
        .set_kind(mask, NodeKind::id_mask(999))
        .unwrap();
    rig.frame(vec![]);
    rig.frame(vec![]);
    assert_eq!(rig.panel.revision, revision);
    // A mask box holds three rows and the hint: taller than a vignette's.
    assert!(node_size(&NodeKind::id_mask(1)).y > node_size(&NodeKind::vignette()).y);
}
