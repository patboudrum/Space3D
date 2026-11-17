//! The graph as data: edits, ordering, and the file format.

use space3d_compositor::{
    BlendMode, GlareMode, GradientShape, Graph, GraphError, NodeId, NodeKind,
};

fn source(graph: &mut Graph, name: &str) -> NodeId {
    graph.add(NodeKind::Source { name: name.into() })
}

#[test]
fn the_default_graph_is_a_chain_ending_in_the_output() {
    let graph = Graph::default();
    let output = graph.output().expect("an output");
    let order = graph.order_for(output);
    let kinds: Vec<_> = order
        .iter()
        .map(|id| graph.node(*id).unwrap().kind.clone())
        .collect();
    assert_eq!(order.len(), 4);
    assert!(matches!(kinds[0], NodeKind::Source { .. }));
    assert!(matches!(kinds[1], NodeKind::Exposure { .. }));
    assert!(matches!(kinds[2], NodeKind::Saturation { .. }));
    assert_eq!(kinds[3], NodeKind::Output);
}

#[test]
fn a_diamond_lists_every_feeder_once_and_before_its_consumers() {
    let mut g = Graph::empty();
    let s = source(&mut g, "a");
    let e = g.add(NodeKind::Exposure { stops: 1.0 });
    let t = g.add(NodeKind::Saturation { amount: 0.0 });
    let m = g.add(NodeKind::Mix {
        mode: BlendMode::Add,
        factor: 1.0,
    });
    let o = g.add(NodeKind::Output);
    for (to, slot, from) in [(e, 0, s), (t, 0, s), (m, 0, e), (m, 1, t), (o, 0, m)] {
        g.connect(to, slot, from).unwrap();
    }
    let order = g.order_for(o);
    assert_eq!(order.len(), 5);
    let at = |id| order.iter().position(|x| *x == id).unwrap();
    assert!(at(s) < at(e) && at(s) < at(t) && at(e) < at(m) && at(t) < at(m) && at(m) < at(o));
}

#[test]
fn unreachable_nodes_are_not_ordered() {
    let mut g = Graph::default();
    let stray = g.add(NodeKind::Exposure { stops: 3.0 });
    let output = g.output().unwrap();
    assert!(!g.order_for(output).contains(&stray));
}

#[test]
fn refuses_cycles_bad_slots_missing_nodes_and_links_from_an_output() {
    let mut g = Graph::empty();
    let a = g.add(NodeKind::Exposure { stops: 0.0 });
    let b = g.add(NodeKind::Exposure { stops: 0.0 });
    let o = g.add(NodeKind::Output);
    g.connect(b, 0, a).unwrap();
    assert_eq!(
        g.connect(a, 0, b),
        Err(GraphError::Cycle { from: b, to: a })
    );
    assert_eq!(
        g.connect(a, 0, a),
        Err(GraphError::Cycle { from: a, to: a })
    );
    assert_eq!(g.connect(a, 1, b), Err(GraphError::NoInput(a, 1)));
    assert_eq!(
        g.connect(a, 0, NodeId(99)),
        Err(GraphError::NoNode(NodeId(99)))
    );
    g.connect(o, 0, b).unwrap();
    assert_eq!(g.connect(a, 0, o), Err(GraphError::FromOutput(o)));
    // A refused link leaves the graph as it was.
    assert_eq!(g.node(a).unwrap().inputs, vec![None]);
}

#[test]
fn removing_a_node_frees_the_inputs_it_fed_and_ids_are_not_reused() {
    let mut g = Graph::default();
    let output = g.output().unwrap();
    let before = g.order_for(output);
    let middle = before[1];
    g.remove(middle).unwrap();
    assert!(g.node(middle).is_none());
    assert_eq!(g.node(before[2]).unwrap().inputs, vec![None]);
    let fresh = g.add(NodeKind::Output);
    assert!(!before.contains(&fresh));
    assert_eq!(g.remove(middle), Err(GraphError::NoNode(middle)));
}

#[test]
fn set_kind_edits_parameters_but_not_the_number_of_inputs() {
    let mut g = Graph::default();
    let exposure = g.order_for(g.output().unwrap())[1];
    g.set_kind(exposure, NodeKind::Exposure { stops: 2.5 })
        .unwrap();
    assert_eq!(
        g.node(exposure).unwrap().kind,
        NodeKind::Exposure { stops: 2.5 }
    );
    let mix = NodeKind::Mix {
        mode: BlendMode::Add,
        factor: 1.0,
    };
    assert!(g.set_kind(exposure, mix).is_err());
}

#[test]
fn a_graph_survives_a_round_trip_through_its_file() {
    let mut g = Graph::default();
    let m = g.add(NodeKind::Mix {
        mode: BlendMode::Screen,
        factor: 0.3,
    });
    let extra = source(&mut g, "depth");
    g.connect(m, 1, extra).unwrap();
    let text = g.to_json();
    let back = Graph::from_json(&text).unwrap();
    assert_eq!(back, g);
    assert_eq!(back.to_json(), text);
    // New nodes keep getting fresh ids after a reload.
    let mut back = back;
    let fresh = back.add(NodeKind::Output);
    assert!(g.node(fresh).is_none());
}

#[test]
fn lens_and_film_nodes_survive_a_round_trip_and_take_one_image() {
    let mut g = Graph::default();
    let kinds = [
        NodeKind::vignette(),
        NodeKind::chromatic_aberration(),
        NodeKind::grain(),
        NodeKind::sharpen(),
    ];
    for kind in &kinds {
        assert_eq!(kind.input_count(), 1);
        g.add(kind.clone());
    }
    let back = Graph::from_json(&g.to_json()).unwrap();
    assert_eq!(back, g);
}

#[test]
fn depth_nodes_take_the_image_and_the_depth_and_survive_a_round_trip() {
    let mut g = Graph::empty();
    let image = source(&mut g, "image");
    let depth = source(&mut g, "depth");
    let mut last = image;
    for kind in [NodeKind::depth_of_field(), NodeKind::depth_fog()] {
        assert_eq!(kind.input_count(), 2);
        let node = g.add(kind);
        last = node;
        g.connect(node, 0, image).unwrap();
        g.connect(node, 1, depth).unwrap();
        assert_eq!(g.node(node).unwrap().inputs.len(), 2);
    }
    let output = g.add(NodeKind::Output);
    g.connect(output, 0, last).unwrap();
    // Both sources are read, so a render supplies the depth pass.
    let mut names = g.source_names();
    names.sort_unstable();
    assert_eq!(names, vec!["depth", "image"]);
    let back = Graph::from_json(&g.to_json()).unwrap();
    assert_eq!(back, g);
}

#[test]
fn a_lut_node_keeps_its_path_and_strength_through_a_round_trip_and_takes_one_image() {
    let mut g = Graph::default();
    let kind = NodeKind::Lut {
        path: "/looks/teal orange.cube".into(),
        strength: 0.75,
    };
    assert_eq!(kind.input_count(), 1);
    assert_eq!(NodeKind::lut().input_count(), 1);
    let id = g.add(kind.clone());
    let back = Graph::from_json(&g.to_json()).unwrap();
    assert_eq!(back.node(id).unwrap().kind, kind);
}

#[test]
fn unusable_files_are_refused_with_a_reason() {
    let good = Graph::default().to_json();
    assert!(matches!(
        Graph::from_json("nope"),
        Err(GraphError::Parse(_))
    ));
    let newer = good.replacen("\"version\": 1", "\"version\": 7", 1);
    assert_eq!(Graph::from_json(&newer), Err(GraphError::Version(7)));
    // A link to a node that does not exist.
    let dangling = good.replacen(
        "\"inputs\": [\n          0\n        ]",
        "\"inputs\": [\n          42\n        ]",
        1,
    );
    assert_ne!(dangling, good, "the test edits something");
    assert_eq!(
        Graph::from_json(&dangling),
        Err(GraphError::NoNode(NodeId(42)))
    );
}

#[test]
fn a_file_with_a_cycle_or_a_wrong_input_count_is_refused() {
    let cyclic = r#"{"version":1,"graph":{"next_id":2,"nodes":[
        {"id":0,"kind":{"type":"Exposure","stops":0.0},"inputs":[1],"position":[0,0]},
        {"id":1,"kind":{"type":"Exposure","stops":0.0},"inputs":[0],"position":[0,0]}]}}"#;
    assert!(matches!(
        Graph::from_json(cyclic),
        Err(GraphError::Cycle { .. })
    ));
    let arity = r#"{"version":1,"graph":{"next_id":1,"nodes":[
        {"id":0,"kind":{"type":"Output"},"inputs":[null,null],"position":[0,0]}]}}"#;
    assert_eq!(
        Graph::from_json(arity),
        Err(GraphError::NoInput(NodeId(0), 2))
    );
    let twice = r#"{"version":1,"graph":{"next_id":1,"nodes":[
        {"id":0,"kind":{"type":"Output"},"inputs":[null],"position":[0,0]},
        {"id":0,"kind":{"type":"Output"},"inputs":[null],"position":[0,0]}]}}"#;
    assert!(matches!(Graph::from_json(twice), Err(GraphError::Parse(_))));
}

#[test]
fn a_node_can_be_moved_without_changing_what_the_graph_computes() {
    let mut graph = Graph::default();
    let output = graph.output().unwrap();
    let order = graph.order_for(output);
    graph.set_position(order[1], [300.0, -20.0]).unwrap();
    assert_eq!(graph.node(order[1]).unwrap().position, [300.0, -20.0]);
    assert_eq!(graph.order_for(output), order);
    assert_eq!(
        graph.set_position(NodeId(99), [0.0, 0.0]),
        Err(GraphError::NoNode(NodeId(99)))
    );
}

#[test]
fn the_sources_an_output_reads_are_listed_once_and_the_others_are_ignored() {
    use space3d_compositor::{IMAGE_SOURCE, SOURCE_NAMES, is_pass_source};
    let mut g = Graph::empty();
    assert!(g.source_names().is_empty(), "no output, nothing is read");
    let (a, b, c, unused) = (
        source(&mut g, "depth"),
        source(&mut g, "image"),
        source(&mut g, "depth"),
        source(&mut g, "ao"),
    );
    let m1 = g.add(NodeKind::Mix {
        mode: BlendMode::Add,
        factor: 1.0,
    });
    let m2 = g.add(NodeKind::Mix {
        mode: BlendMode::Add,
        factor: 1.0,
    });
    let o = g.add(NodeKind::Output);
    for (to, slot, from) in [(m1, 0, a), (m1, 1, b), (m2, 0, m1), (m2, 1, c), (o, 0, m2)] {
        g.connect(to, slot, from).unwrap();
    }
    let _ = unused;
    let mut names = g.source_names();
    names.sort_unstable();
    assert_eq!(names, ["depth", "image"]);
    assert!(is_pass_source("depth") && !is_pass_source(IMAGE_SOURCE) && !is_pass_source("x"));
    assert!(
        SOURCE_NAMES
            .iter()
            .all(|n| *n == IMAGE_SOURCE || is_pass_source(n))
    );
}

#[test]
fn a_glare_has_one_input_changes_mode_in_place_and_survives_its_file() {
    let mut g = Graph::default();
    let glare = g.add(NodeKind::glare());
    assert_eq!(g.node(glare).unwrap().inputs.len(), 1);
    let NodeKind::Glare { mode, .. } = g.node(glare).unwrap().kind.clone() else {
        panic!("not a glare");
    };
    assert_eq!(mode, GlareMode::Streaks, "the default is the streak");
    let mut bloom = NodeKind::glare();
    if let NodeKind::Glare {
        mode, directions, ..
    } = &mut bloom
    {
        *mode = GlareMode::Bloom;
        *directions = 3;
    }
    g.set_kind(glare, bloom).unwrap();
    let back = Graph::from_json(&g.to_json()).unwrap();
    assert_eq!(back, g);
    assert_eq!(back.node(glare).unwrap().kind, g.node(glare).unwrap().kind);
}

#[test]
fn grading_nodes_have_one_input_and_keep_their_curves_through_the_file() {
    let mut g = Graph::default();
    let curves = g.add(NodeKind::curves());
    let tone = g.add(NodeKind::split_tone());
    assert_eq!(g.node(curves).unwrap().inputs.len(), 1);
    assert_eq!(g.node(tone).unwrap().inputs.len(), 1);
    let mut bent = NodeKind::curves();
    if let NodeKind::Curves { red, .. } = &mut bent {
        red.points = vec![[0.0, 0.1], [0.4, 0.3], [1.0, 1.0]];
    }
    g.set_kind(curves, bent.clone()).unwrap();
    let back = Graph::from_json(&g.to_json()).unwrap();
    assert_eq!(back, g);
    assert_eq!(back.node(curves).unwrap().kind, bent);
}

#[test]
fn a_gradient_takes_no_image_and_survives_its_file() {
    let mut g = Graph::empty();
    let kind = NodeKind::Gradient {
        shape: GradientShape::Radial,
        angle: 33.0,
        center: [0.25, 0.75],
        length: 0.6,
        start: [0.1, 0.2, 0.3],
        end: [4.0, 2.0, 1.0],
        mask: true,
        invert: true,
    };
    assert_eq!(kind.input_count(), 0);
    assert_eq!(NodeKind::gradient().input_count(), 0);
    let gradient = g.add(kind);
    assert!(g.node(gradient).unwrap().inputs.is_empty());
    let output = g.add(NodeKind::Output);
    g.connect(output, 0, gradient).unwrap();
    assert!(g.source_names().is_empty(), "a gradient reads no source");
    let back = Graph::from_json(&g.to_json()).unwrap();
    assert_eq!(back, g);
    // Nothing can be plugged into it.
    assert!(g.connect(gradient, 0, output).is_err());
}

#[test]
fn a_painting_takes_one_image_and_survives_its_file() {
    let mut g = Graph::empty();
    let kind = NodeKind::Paint {
        radius: 7.5,
        flatness: 3.0,
        strength: 0.4,
    };
    assert_eq!(kind.input_count(), 1);
    assert_eq!(NodeKind::paint().input_count(), 1);
    let source = g.add(NodeKind::Source {
        name: "image".into(),
    });
    let paint = g.add(kind);
    let output = g.add(NodeKind::Output);
    g.connect(paint, 0, source).unwrap();
    g.connect(output, 0, paint).unwrap();
    let back = Graph::from_json(&g.to_json()).unwrap();
    assert_eq!(back, g);
}
