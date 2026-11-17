//! The gradient node on the GPU, against values worked out on the processor.

mod common;

use common::compositor;
use space3d_compositor::{
    BlendMode, CompositeError, GradientShape, Graph, MAX_GRADIENT_LENGTH, NodeKind, SourceImage,
};

type Rgba = [f32; 4];

const W: u32 = 40;
const H: u32 = 24;

#[allow(clippy::too_many_arguments)]
fn gradient(
    shape: GradientShape,
    angle: f32,
    center: [f32; 2],
    length: f32,
    start: [f32; 3],
    end: [f32; 3],
    mask: bool,
    invert: bool,
) -> NodeKind {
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

fn grey() -> Vec<f32> {
    vec![0.5; (W * H * 4) as usize]
}

/// Evaluates `kind` (feeding the output) next to an unrelated source that gives the size.
fn run(kind: NodeKind) -> Result<Vec<Rgba>, CompositeError> {
    let c = compositor().expect("a Vulkan device (llvmpipe)");
    let rgba = grey();
    let mut graph = Graph::empty();
    let node = graph.add(kind);
    let output = graph.add(NodeKind::Output);
    graph.connect(output, 0, node).unwrap();
    let source = SourceImage {
        name: "image",
        size: [W, H],
        rgba: &rgba,
    };
    let out = c.evaluate(&graph, &[source])?.read_linear().unwrap();
    Ok(out.chunks(4).map(|p| [p[0], p[1], p[2], p[3]]).collect())
}

/// The ramp position the documentation of the node describes, in `0..=1` before flipping.
fn ramp(shape: GradientShape, angle: f32, center: [f32; 2], length: f32, x: u32, y: u32) -> f32 {
    let (w, h) = (W as f32, H as f32);
    let (px, py) = (
        x as f32 + 0.5 - center[0] * w,
        y as f32 + 0.5 - center[1] * h,
    );
    let reach = length * w;
    let t = match shape {
        GradientShape::Radial => (px * px + py * py).sqrt() / reach,
        GradientShape::Linear => {
            let a = angle.to_radians();
            // Counter-clockwise on screen, y down.
            0.5 + (px * a.cos() - py * a.sin()) / reach
        }
    };
    t.clamp(0.0, 1.0)
}

fn check_mask(shape: GradientShape, angle: f32, center: [f32; 2], length: f32, invert: bool) {
    let got = run(gradient(
        shape, angle, center, length, [0.9; 3], [0.1; 3], true, invert,
    ))
    .unwrap();
    assert_eq!(got.len(), (W * H) as usize);
    for y in 0..H {
        for x in 0..W {
            let mut want = ramp(shape, angle, center, length, x, y);
            if invert {
                want = 1.0 - want;
            }
            let p = got[(y * W + x) as usize];
            for (k, v) in p.iter().take(3).enumerate() {
                assert!(
                    (v - want).abs() < 2.0e-3,
                    "{shape:?} {angle}° at ({x},{y}) channel {k}: {v} != {want}"
                );
            }
            assert_eq!(p[3], 1.0);
        }
    }
}

#[test]
fn a_linear_mask_follows_its_angle_centre_and_length() {
    use GradientShape::Linear;
    // Left to right, bottom to top, right to left, and a slanted ramp off-centre.
    check_mask(Linear, 0.0, [0.5, 0.5], 1.0, false);
    check_mask(Linear, 90.0, [0.5, 0.5], 1.0, false);
    check_mask(Linear, 180.0, [0.5, 0.5], 1.0, false);
    check_mask(Linear, 30.0, [0.3, 0.6], 0.45, false);
    check_mask(Linear, -140.0, [0.8, 0.2], 0.2, true);
}

#[test]
fn a_radial_mask_grows_from_its_centre() {
    use GradientShape::Radial;
    check_mask(Radial, 0.0, [0.5, 0.5], 0.5, false);
    check_mask(Radial, 77.0, [0.2, 0.9], 0.8, false);
    check_mask(Radial, 0.0, [0.5, 0.5], 0.5, true);
}

#[test]
fn the_direction_is_counter_clockwise_on_screen() {
    // 90° grows upwards: the top row is whiter than the bottom row; 0° grows to the right.
    let up = run(gradient(
        GradientShape::Linear,
        90.0,
        [0.5, 0.5],
        1.0,
        [0.0; 3],
        [1.0; 3],
        true,
        false,
    ))
    .unwrap();
    assert!(up[0][0] > up[((H - 1) * W) as usize][0] + 0.1);
    let right = run(NodeKind::gradient()).unwrap();
    // The default goes from black to orange, left to right.
    assert!(right[(W - 1) as usize][0] > right[0][0] + 0.1);
}

#[test]
fn colours_blend_in_linear_light_and_keep_their_range() {
    let start = [0.0, 0.5, 4.0];
    let end = [8.0, 0.25, 0.0];
    let got = run(gradient(
        GradientShape::Linear,
        0.0,
        [0.5, 0.5],
        1.0,
        start,
        end,
        false,
        false,
    ))
    .unwrap();
    for x in [0u32, 7, 20, 33, W - 1] {
        let t = ramp(GradientShape::Linear, 0.0, [0.5, 0.5], 1.0, x, 5);
        let p = got[(5 * W + x) as usize];
        for k in 0..3 {
            let want = start[k] + (end[k] - start[k]) * t;
            assert!(
                (p[k] - want).abs() <= 2.0e-3 * want.abs().max(1.0),
                "x {x} channel {k}: {} != {want}",
                p[k]
            );
        }
    }
    // Beyond the ramp the colours are held: before the start and after the end.
    let short = run(gradient(
        GradientShape::Linear,
        0.0,
        [0.5, 0.5],
        0.25,
        start,
        end,
        false,
        false,
    ))
    .unwrap();
    assert_eq!(&short[0][..3], &start);
    assert_eq!(&short[(W - 1) as usize][..3], &end);
    // Inverting swaps the ends.
    let flipped = run(gradient(
        GradientShape::Linear,
        0.0,
        [0.5, 0.5],
        0.25,
        start,
        end,
        false,
        true,
    ))
    .unwrap();
    assert_eq!(&flipped[0][..3], &end);
    assert_eq!(&flipped[(W - 1) as usize][..3], &start);
}

#[test]
fn a_mask_ignores_the_colours() {
    let a = run(gradient(
        GradientShape::Radial,
        0.0,
        [0.5, 0.5],
        0.5,
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        true,
        false,
    ))
    .unwrap();
    let b = run(gradient(
        GradientShape::Radial,
        0.0,
        [0.5, 0.5],
        0.5,
        [0.0; 3],
        [0.0; 3],
        true,
        false,
    ))
    .unwrap();
    assert_eq!(a, b);
    for p in &a {
        assert!(p[0] == p[1] && p[1] == p[2]);
    }
}

#[test]
fn absurd_lengths_stay_finite_and_bounded() {
    for length in [0.0, -3.0, 1.0e-9, 1.0e9, f32::INFINITY] {
        let got = run(gradient(
            GradientShape::Linear,
            10.0,
            [0.5, 0.5],
            length,
            [0.0; 3],
            [1.0; 3],
            true,
            false,
        ))
        .unwrap();
        assert!(
            got.iter()
                .flatten()
                .all(|v| v.is_finite() && (0.0..=1.0).contains(v)),
            "length {length}"
        );
    }
    // A ramp longer than the limit is cut to it.
    let cut = run(gradient(
        GradientShape::Linear,
        0.0,
        [0.5, 0.5],
        1.0e9,
        [0.0; 3],
        [1.0; 3],
        true,
        false,
    ))
    .unwrap();
    let limit = ramp(
        GradientShape::Linear,
        0.0,
        [0.5, 0.5],
        MAX_GRADIENT_LENGTH,
        0,
        0,
    );
    assert!((cut[0][0] - limit).abs() < 2.0e-3);
}

#[test]
fn a_gradient_mask_decides_where_a_mix_applies() {
    let c = compositor().expect("a Vulkan device (llvmpipe)");
    let (dark, light) = (
        vec![0.0; (W * H * 4) as usize],
        vec![1.0; (W * H * 4) as usize],
    );
    let mut graph = Graph::empty();
    let a = graph.add(NodeKind::Source { name: "a".into() });
    let b = graph.add(NodeKind::Source { name: "b".into() });
    let ramp_node = graph.add(gradient(
        GradientShape::Linear,
        0.0,
        [0.5, 0.5],
        1.0,
        [0.0; 3],
        [1.0; 3],
        true,
        false,
    ));
    let mix = graph.add(NodeKind::Mix {
        mode: BlendMode::Mix,
        factor: 1.0,
    });
    let output = graph.add(NodeKind::Output);
    graph.connect(mix, 0, a).unwrap();
    graph.connect(mix, 1, b).unwrap();
    graph.connect(mix, 2, ramp_node).unwrap();
    graph.connect(output, 0, mix).unwrap();
    let sources = [("a", &dark), ("b", &light)].map(|(name, rgba)| SourceImage {
        name,
        size: [W, H],
        rgba,
    });
    let out = c.evaluate(&graph, &sources).unwrap().read_linear().unwrap();
    for x in 0..W {
        let want = ramp(GradientShape::Linear, 0.0, [0.5, 0.5], 1.0, x, 3);
        let got = out[((3 * W + x) * 4) as usize];
        assert!((got - want).abs() < 2.0e-3, "x {x}: {got} != {want}");
    }
}

#[test]
fn a_graph_of_gradients_alone_takes_the_size_of_the_first_image_supplied() {
    // Without a gradient the same graph has no size (see the tests of the graph evaluation).
    let c = compositor().expect("a Vulkan device (llvmpipe)");
    let mut graph = Graph::empty();
    let node = graph.add(NodeKind::gradient());
    let output = graph.add(NodeKind::Output);
    graph.connect(output, 0, node).unwrap();
    assert!(matches!(
        c.evaluate(&graph, &[]),
        Err(CompositeError::NoSource)
    ));
    let rgba = vec![0.0; (7 * 5 * 4) as usize];
    let image = SourceImage {
        name: "image",
        size: [7, 5],
        rgba: &rgba,
    };
    let done = c.evaluate(&graph, &[image]).unwrap();
    assert_eq!(done.size(), [7, 5]);
    // An unusable image is refused rather than used for its size.
    let bad = SourceImage {
        name: "image",
        size: [0, 5],
        rgba: &[],
    };
    assert!(matches!(
        c.evaluate(&graph, &[bad]),
        Err(CompositeError::BadImage(..))
    ));
}
