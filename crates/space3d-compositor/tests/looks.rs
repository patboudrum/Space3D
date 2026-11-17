//! The shipped looks: well-formed graphs that run on any render.

mod common;

use common::compositor;
use space3d_compositor::{Graph, Look, NodeKind, SourceImage};

const W: u32 = 48;
const H: u32 = 32;

/// A picture with a dark sky, a bright warm spot and a mid-grey ramp: enough to move every node.
fn picture() -> Vec<f32> {
    let mut out = Vec::new();
    for y in 0..H {
        for x in 0..W {
            let (fx, fy) = (x as f32 / W as f32, y as f32 / H as f32);
            let spot = (-(((fx - 0.7).powi(2) + (fy - 0.4).powi(2)) / 0.01)).exp() * 6.0;
            let v = 0.05 + 0.4 * fx * fy;
            out.extend([v + spot, v + 0.6 * spot, v + 0.3 * spot, 1.0]);
        }
    }
    out
}

fn run(graph: &Graph) -> Vec<f32> {
    let c = compositor().expect("a Vulkan device (llvmpipe)");
    let rgba = picture();
    let source = SourceImage {
        name: "image",
        size: [W, H],
        rgba: &rgba,
    };
    c.evaluate(graph, &[source]).unwrap().read_linear().unwrap()
}

#[test]
fn every_look_is_a_valid_graph_that_reads_only_the_picture_and_reaches_every_node() {
    for look in Look::ALL {
        let graph = look.graph();
        let output = graph.output().unwrap_or_else(|| panic!("{}", look.id()));
        assert_eq!(graph.source_names(), ["image"], "{}", look.id());
        // Nothing is left dangling: every node feeds the output.
        let used = graph.order_for(output);
        assert_eq!(used.len(), graph.nodes().len(), "{}", look.id());
        // No empty input but a mix's optional mask (an empty mask means "everywhere").
        for node in graph.nodes() {
            let needed = match node.kind {
                NodeKind::Mix { .. } => 2,
                _ => node.inputs.len(),
            };
            assert!(
                node.inputs[..needed].iter().all(Option::is_some),
                "{}: {:?}",
                look.id(),
                node.id
            );
        }
        // Only the picture: no data pass, no file on disk.
        assert!(graph.nodes().iter().all(|n| !matches!(
            &n.kind,
            NodeKind::Lut { .. }
                | NodeKind::DepthOfField { .. }
                | NodeKind::DepthFog { .. }
                | NodeKind::IdMask { .. }
        )));
        assert_eq!(
            Graph::from_json(&graph.to_json()).unwrap(),
            graph,
            "{}",
            look.id()
        );
    }
}

#[test]
fn the_looks_have_distinct_ids_and_graphs_and_a_look_is_always_built_the_same() {
    let ids: Vec<_> = Look::ALL.iter().map(|l| l.id()).collect();
    for (i, a) in ids.iter().enumerate() {
        assert!(!ids[i + 1..].contains(a), "{a}");
    }
    for look in Look::ALL {
        assert_eq!(look.graph(), look.graph());
        for other in Look::ALL.into_iter().filter(|o| *o != look) {
            assert_ne!(look.graph(), other.graph());
        }
    }
}

#[test]
fn each_look_runs_gives_a_finite_picture_of_the_same_size_and_changes_it() {
    let original = picture();
    let mut results = Vec::new();
    for look in Look::ALL {
        let out = run(&look.graph());
        assert_eq!(out.len(), original.len(), "{}", look.id());
        assert!(out.iter().all(|v| v.is_finite()), "{}", look.id());
        let moved = out
            .iter()
            .zip(&original)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(moved > 0.05, "{} left the picture as it was", look.id());
        // Grain and the rest never push a pixel out of the alpha range.
        assert!(
            out.chunks(4).all(|p| (p[3] - 1.0).abs() < 1e-2),
            "{}",
            look.id()
        );
        results.push(out);
    }
    for (i, a) in results.iter().enumerate() {
        for b in &results[i + 1..] {
            assert_ne!(a, b);
        }
    }
}

#[test]
fn a_look_gives_the_same_picture_twice() {
    for look in Look::ALL {
        assert_eq!(run(&look.graph()), run(&look.graph()), "{}", look.id());
    }
}

#[test]
fn the_retro_look_streaks_orange_sideways_from_the_bright_spot_and_the_sunset_warms_the_bottom() {
    // Retro: the streak runs along x from the spot (x ≈ 0.7·W, y ≈ 0.4·H): at the spot's row, the
    // pixel beside it is redder than the same pixel in the original, relative to blue.
    let original = picture();
    let retro = run(&Look::RetroBerkey.graph());
    let at = |img: &[f32], x: u32, y: u32| {
        let i = (y * W + x) as usize * 4;
        [img[i], img[i + 1], img[i + 2]]
    };
    let (x, y) = ((0.9 * W as f32) as u32, (0.4 * H as f32) as u32);
    let (o, r) = (at(&original, x, y), at(&retro, x, y));
    assert!(r[0] - r[2] > o[0] - o[2], "{o:?} -> {r:?}");

    // Sunset: the bottom row gains red against blue more than the top row does.
    let sunset = run(&Look::SunsetMegacity.graph());
    let shift = |img: &[f32], y: u32| {
        let i = (y * W + 2) as usize * 4;
        (img[i] - img[i + 2]) - (original[i] - original[i + 2])
    };
    assert!(
        shift(&sunset, H - 1) > shift(&sunset, 0),
        "gradient not warm at the bottom"
    );
}

#[test]
fn the_retro_glare_is_a_horizontal_orange_streak_not_a_round_halo() {
    let glare = Look::RetroBerkey
        .graph()
        .nodes()
        .iter()
        .find(|n| matches!(n.kind, NodeKind::Glare { .. }))
        .expect("the retro look has a glare")
        .kind
        .clone();
    let mut graph = Graph::empty();
    let source = graph.add(NodeKind::Source {
        name: "image".into(),
    });
    let node = graph.add(glare);
    let output = graph.add(NodeKind::Output);
    graph.connect(node, 0, source).unwrap();
    graph.connect(output, 0, node).unwrap();
    let (original, lit) = (picture(), run(&graph));
    // What the glare added, 10 px right of the spot (33, 13) and 10 px below it.
    let added = |x: u32, y: u32| {
        let i = (y * W + x) as usize * 4;
        [0, 1, 2].map(|c| lit[i + c] - original[i + c])
    };
    let (beside, below) = (added(43, 13), added(33, 23));
    assert!(
        beside[0] > 3.0 * below[0].max(1e-4),
        "{beside:?} vs {below:?}"
    );
    assert!(beside[0] > 2.0 * beside[2], "not orange: {beside:?}");
}
