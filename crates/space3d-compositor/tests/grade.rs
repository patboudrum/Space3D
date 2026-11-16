//! The colour grading nodes on the GPU, on a row of known pixels.

mod common;

use common::compositor;
use space3d_compositor::{Curve, Graph, NodeKind, SourceImage};

/// Runs `kinds` one after the other on a row of grey pixels (value, value, value, alpha 0.5).
fn run(kinds: Vec<NodeKind>, greys: &[f32]) -> Vec<[f32; 4]> {
    let c = compositor().expect("a Vulkan device (llvmpipe)");
    let pixels: Vec<f32> = greys.iter().flat_map(|g| [*g, *g, *g, 0.5]).collect();
    let mut graph = Graph::empty();
    let mut last = graph.add(NodeKind::Source { name: "a".into() });
    for kind in kinds {
        let node = graph.add(kind);
        graph.connect(node, 0, last).unwrap();
        last = node;
    }
    let output = graph.add(NodeKind::Output);
    graph.connect(output, 0, last).unwrap();
    let source = SourceImage {
        name: "a",
        size: [greys.len() as u32, 1],
        rgba: &pixels,
    };
    let out = c
        .evaluate(&graph, &[source])
        .unwrap()
        .read_linear()
        .unwrap();
    out.chunks(4).map(|p| [p[0], p[1], p[2], p[3]]).collect()
}

fn line(from: f32, to: f32) -> Curve {
    Curve {
        points: vec![[0.0, from], [1.0, to]],
    }
}

fn curves(master: Curve, red: Curve, green: Curve, blue: Curve) -> NodeKind {
    NodeKind::Curves {
        master,
        red,
        green,
        blue,
    }
}

const GAMMA: f32 = 2.2;
fn encode(v: f32) -> f32 {
    v.powf(1.0 / GAMMA)
}
fn decode(v: f32) -> f32 {
    v.powf(GAMMA)
}

fn close(a: f32, b: f32, what: &str) {
    assert!(
        (a - b).abs() <= 2e-3 * b.abs().max(0.1),
        "{what}: {a} != {b}"
    );
}

#[test]
fn identity_curves_change_nothing_not_even_a_bright_value() {
    let greys = [0.0, 0.001, 0.02, 0.18, 0.5, 1.0, 3.0, 40.0];
    let out = run(vec![NodeKind::curves()], &greys);
    for (pixel, grey) in out.iter().zip(greys) {
        for channel in &pixel[..3] {
            close(*channel, grey, &format!("grey {grey}"));
        }
        assert_eq!(pixel[3], 0.5, "alpha is kept");
    }
}

#[test]
fn the_master_curve_acts_on_every_channel() {
    // Lifting the blacks to 0.2 (display) turns black into 0.2^2.2 in linear light.
    let lift = curves(
        line(0.2, 1.0),
        Curve::identity(),
        Curve::identity(),
        Curve::identity(),
    );
    let out = run(vec![lift], &[0.0, 1.0]);
    for channel in &out[0][..3] {
        close(*channel, decode(0.2), "lifted black");
    }
    for channel in &out[1][..3] {
        close(*channel, 1.0, "white stays");
    }
}

#[test]
fn a_channel_curve_acts_on_its_channel_only() {
    let halve_red = curves(
        Curve::identity(),
        line(0.0, 0.5),
        Curve::identity(),
        Curve::identity(),
    );
    let out = run(vec![halve_red], &[0.5]);
    close(out[0][0], decode(encode(0.5) * 0.5), "red");
    close(out[0][1], 0.5, "green");
    close(out[0][2], 0.5, "blue");
    assert_eq!(out[0][3], 0.5);
}

#[test]
fn the_channel_curve_comes_after_the_master_curve() {
    // Master halves, red then lifts its blacks: red = 0.1 + 0.9 * (x / 2), not (0.1 + 0.9x) / 2.
    let node = curves(
        line(0.0, 0.5),
        line(0.1, 1.0),
        Curve::identity(),
        Curve::identity(),
    );
    let x = encode(0.5);
    let out = run(vec![node], &[0.5]);
    close(out[0][0], decode(0.1 + 0.9 * (x * 0.5)), "red");
    close(out[0][1], decode(x * 0.5), "green: master only");
}

#[test]
fn a_bent_curve_with_a_knee_follows_its_points() {
    let s_curve = Curve {
        points: vec![[0.0, 0.0], [0.25, 0.1], [0.75, 0.9], [1.0, 1.0]],
    };
    let node = curves(
        s_curve,
        Curve::identity(),
        Curve::identity(),
        Curve::identity(),
    );
    let out = run(vec![node], &[decode(0.25), decode(0.75)]);
    close(out[0][0], decode(0.1), "shadow point");
    close(out[1][0], decode(0.9), "highlight point");
}

fn split(shadows: [f32; 3], highlights: [f32; 3], balance: f32, strength: f32) -> NodeKind {
    NodeKind::SplitTone {
        shadows,
        highlights,
        balance,
        strength,
    }
}

#[test]
fn white_tints_or_no_strength_change_nothing() {
    let greys = [0.01, 0.18, 0.8, 4.0];
    for node in [
        split([1.0; 3], [1.0; 3], 0.0, 1.0),
        split([0.2, 0.5, 1.0], [1.0, 0.5, 0.2], 0.3, 0.0),
    ] {
        let out = run(vec![node], &greys);
        for (pixel, grey) in out.iter().zip(greys) {
            for channel in &pixel[..3] {
                close(*channel, grey, &format!("grey {grey}"));
            }
        }
    }
}

/// The gain a tint gives, scaled to keep the brightness.
fn gain(tint: [f32; 3]) -> [f32; 3] {
    let mean = tint.iter().sum::<f32>() / 3.0;
    tint.map(|v| v / mean)
}

#[test]
fn shadows_take_the_shadow_tint_and_highlights_the_highlight_tint() {
    let (shadows, highlights) = ([0.55, 0.85, 1.0], [1.0, 0.8, 0.55]);
    let out = run(vec![split(shadows, highlights, 0.0, 1.0)], &[0.02, 0.9]);
    for (c, (want, name)) in [(gain(shadows), "shadow"), (gain(highlights), "highlight")]
        .iter()
        .enumerate()
    {
        let grey = [0.02, 0.9][c];
        for k in 0..3 {
            close(out[c][k], grey * want[k], &format!("{name} channel {k}"));
        }
    }
}

#[test]
fn the_balance_moves_the_boundary_between_shadows_and_highlights() {
    let (shadows, highlights) = ([0.5, 1.0, 1.0], [1.0, 1.0, 0.5]);
    // A dark pixel: red is dimmed by the shadow tint, brightened by the highlight one.
    let red =
        |balance: f32| run(vec![split(shadows, highlights, balance, 1.0)], &[0.05])[0][0] / 0.05;
    assert!(red(0.0) < 0.9, "shadow at the middle: {}", red(0.0));
    assert!(
        red(-1.0) > 1.1,
        "highlight when everything is: {}",
        red(-1.0)
    );
    assert!(red(1.0) < red(0.0) + 1e-3, "more shadow, not less");
}

#[test]
fn grading_nodes_chain_and_keep_their_neighbours_intact() {
    let lift = curves(
        line(0.2, 1.0),
        Curve::identity(),
        Curve::identity(),
        Curve::identity(),
    );
    let chain = vec![
        NodeKind::Exposure { stops: 1.0 },
        lift,
        split([1.0; 3], [1.0; 3], 0.0, 1.0),
        NodeKind::Saturation { amount: 1.0 },
    ];
    let out = run(chain, &[0.0, 0.25]);
    close(out[0][0], decode(0.2), "black lifted after exposure");
    // 0.25 doubled = 0.5, then the lifted curve maps display x to 0.2 + 0.8 x.
    close(out[1][0], decode(0.2 + 0.8 * encode(0.5)), "mid");
}
