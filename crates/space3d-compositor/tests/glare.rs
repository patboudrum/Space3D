//! The glare node on the GPU: a bright point on black shows where the light goes.

mod common;

use common::compositor;
use space3d_compositor::{GlareMode, Graph, NodeKind, SourceImage};

const W: u32 = 129;
const H: u32 = 65;
const CENTRE: [u32; 2] = [64, 32];

/// Black with one pixel of `value` in the middle.
fn point(value: f32) -> Vec<f32> {
    let mut pixels = vec![0.0; (W * H * 4) as usize];
    let i = ((CENTRE[1] * W + CENTRE[0]) * 4) as usize;
    pixels[i..i + 4].copy_from_slice(&[value, value, value, 1.0]);
    pixels
}

fn glare(mode: GlareMode, size: f32, angle: f32, directions: u32) -> NodeKind {
    NodeKind::Glare {
        mode,
        threshold: 1.0,
        intensity: 1.0,
        size,
        angle,
        directions,
        tint: [1.0, 0.5, 0.25],
    }
}

fn run(kinds: Vec<NodeKind>, image: &[f32]) -> Vec<f32> {
    let c = compositor().expect("a Vulkan device (llvmpipe)");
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
        size: [W, H],
        rgba: image,
    };
    c.evaluate(&graph, &[source])
        .unwrap()
        .read_linear()
        .unwrap()
}

/// The glow alone: the render minus the image (the point itself is not glow).
fn glow(kinds: Vec<NodeKind>, value: f32) -> Vec<f32> {
    let image = point(value);
    let out = run(kinds, &image);
    out.iter().zip(&image).map(|(o, i)| o - i).collect()
}

/// Equal up to the half-float rounding of the stored image.
fn same(got: &[f32], want: &[f32]) {
    assert_eq!(got.len(), want.len());
    let worst = got
        .iter()
        .zip(want)
        .map(|(g, w)| (g - w).abs() / (w.abs() + 1.0))
        .fold(0.0, f32::max);
    assert!(worst < 1e-3, "worst difference {worst}");
}

/// Red of the glow at an offset from the centre.
fn at(glow: &[f32], dx: i32, dy: i32) -> f32 {
    let x = (CENTRE[0] as i32 + dx) as usize;
    let y = (CENTRE[1] as i32 + dy) as usize;
    glow[(y * W as usize + x) * 4]
}

#[test]
fn a_horizontal_streak_stays_on_its_row_and_takes_the_tint() {
    let g = glow(vec![glare(GlareMode::Streaks, 0.1, 0.0, 1)], 10.0);
    for d in [3, 8, 12] {
        assert!(at(&g, d, 0) > 1e-3, "right at {d}");
        assert!(
            (at(&g, d, 0) - at(&g, -d, 0)).abs() < 1e-3 * at(&g, d, 0) + 1e-5,
            "symmetric at {d}"
        );
        assert_eq!(at(&g, d, 3), 0.0, "other rows stay dark at {d}");
    }
    assert!(
        at(&g, 3, 0) > at(&g, 8, 0) && at(&g, 8, 0) > at(&g, 12, 0),
        "it fades"
    );
    let i = ((CENTRE[1] * W + CENTRE[0] + 6) * 4) as usize;
    let (r, green, b) = (g[i], g[i + 1], g[i + 2]);
    assert!(
        (green / r - 0.5).abs() < 2e-3 && (b / r - 0.25).abs() < 2e-3,
        "tint {r} {green} {b}"
    );
    assert_eq!(g[i + 3], 0.0, "alpha of the image is kept");
}

#[test]
fn the_streak_carries_the_light_above_the_threshold() {
    // Peak 10, threshold 1 (soft knee 0.5): 9 is kept; the blur only moves it around.
    let g = glow(vec![glare(GlareMode::Streaks, 0.1, 0.0, 1)], 10.0);
    let sum: f32 = (0..W as i32).map(|x| at(&g, x - CENTRE[0] as i32, 0)).sum();
    assert!((sum - 9.0).abs() < 0.3, "sum {sum}");
}

#[test]
fn light_below_the_threshold_adds_nothing() {
    let image = point(0.4);
    let out = run(vec![glare(GlareMode::Streaks, 0.2, 0.0, 1)], &image);
    same(&out, &image);
    let mut zero = glare(GlareMode::Bloom, 0.2, 0.0, 1);
    if let NodeKind::Glare { intensity, .. } = &mut zero {
        *intensity = 0.0;
    }
    let image = point(50.0);
    same(&run(vec![zero], &image), &image);
}

#[test]
fn the_angle_turns_the_streak_counter_clockwise() {
    let up = glow(vec![glare(GlareMode::Streaks, 0.1, 90.0, 1)], 10.0);
    assert!(
        at(&up, 0, -5) > 1e-3 && at(&up, 0, 5) > 1e-3,
        "vertical line"
    );
    assert_eq!(at(&up, 5, 0), 0.0);
    let slanted = glow(vec![glare(GlareMode::Streaks, 0.1, 45.0, 1)], 10.0);
    // Up and to the right on screen is up (negative y) and right.
    assert!(at(&slanted, 5, -5) > 4.0 * at(&slanted, 5, 5), "45 degrees");
    assert!(at(&slanted, 5, -5) > 1e-3);
}

#[test]
fn two_directions_draw_a_cross_without_the_diagonals() {
    let g = glow(vec![glare(GlareMode::Streaks, 0.1, 0.0, 2)], 10.0);
    assert!(at(&g, 6, 0) > 1e-3 && at(&g, 0, 6) > 1e-3);
    assert_eq!(at(&g, 6, 6), 0.0);
    let one = glow(vec![glare(GlareMode::Streaks, 0.1, 0.0, 1)], 10.0);
    assert!(
        (at(&g, 6, 0) - at(&one, 6, 0)).abs() < 1e-4,
        "each line is as bright as alone"
    );
}

#[test]
fn a_bloom_spreads_the_same_way_in_every_direction() {
    let g = glow(vec![glare(GlareMode::Bloom, 0.15, 0.0, 1)], 10.0);
    for d in [2, 6, 12] {
        assert!(at(&g, d, 0) > 1e-4, "halo at {d}");
        let across = at(&g, 0, d);
        assert!(
            (at(&g, d, 0) - across).abs() < 5e-3 * across + 1e-6,
            "round at {d}"
        );
        assert!(
            (at(&g, d, d) - at(&g, -d, -d)).abs() < 1e-4,
            "diagonal at {d}"
        );
    }
    assert!(at(&g, 4, 4) > 1e-4, "a halo fills the diagonals");
    assert!(at(&g, 2, 0) > at(&g, 12, 0), "it fades");
}

#[test]
fn nodes_after_a_glare_read_its_result_although_textures_are_recycled() {
    let image = point(10.0);
    let streak = glare(GlareMode::Streaks, 0.1, 30.0, 3);
    let once = run(vec![streak.clone()], &image);
    let then_exposed = run(
        vec![streak.clone(), NodeKind::Exposure { stops: 1.0 }],
        &image,
    );
    for (i, (a, b)) in once.chunks(4).zip(then_exposed.chunks(4)).enumerate() {
        for c in 0..3 {
            let tolerance = 3e-3 * a[c] + 2e-4;
            assert!(
                (a[c] * 2.0 - b[c]).abs() <= tolerance,
                "pixel {i}: {} vs {}",
                a[c] * 2.0,
                b[c]
            );
        }
    }
    let twice = run(
        vec![NodeKind::Exposure { stops: 0.0 }, streak.clone(), streak],
        &image,
    );
    assert!(twice.iter().all(|v| v.is_finite()));
}

#[test]
fn a_streak_fades_smoothly_like_an_exponential_and_a_halo_like_a_bell() {
    // Reach 0.1 * 129 = 12.9 pixels: the streak fades with a length of a quarter of it.
    let streak = glow(vec![glare(GlareMode::Streaks, 0.1, 0.0, 1)], 10.0);
    let per_pixel = (-1.0f32 / (12.9 / 4.0)).exp();
    // Taps of the last pass lie 2.6 pixels apart here (the image is tiny), hence the ripple.
    for d in 3..12 {
        let ratio = at(&streak, d + 1, 0) / at(&streak, d, 0);
        assert!(
            (ratio / per_pixel - 1.0).abs() < 0.2,
            "at {d}: {ratio} vs {per_pixel}"
        );
    }
    let overall = at(&streak, 11, 0) / at(&streak, 3, 0);
    assert!(
        (overall / per_pixel.powi(8) - 1.0).abs() < 0.1,
        "overall {overall}"
    );
    // The halo has no steps: it goes down at every pixel, ever more slowly after the bend.
    let halo = glow(vec![glare(GlareMode::Bloom, 0.15, 0.0, 1)], 10.0);
    for d in 1..16 {
        assert!(at(&halo, d + 1, 0) < at(&halo, d, 0), "halo at {d}");
        assert!(at(&halo, 0, d + 1) < at(&halo, 0, d), "halo at {d} (down)");
    }
}
