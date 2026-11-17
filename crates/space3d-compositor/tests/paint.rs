//! The painting node on the GPU, against a processor version of the same filter.

mod common;

use common::compositor;
use space3d_compositor::{Graph, MAX_PAINT_FLATNESS, MAX_PAINT_RADIUS, NodeKind, SourceImage};

type Rgba = [f32; 4];

/// A `w`×`h` image of RGBA pixels from `f(x, y)`.
fn image(w: u32, h: u32, f: impl Fn(u32, u32) -> Rgba) -> Vec<Rgba> {
    (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| f(x, y))
        .collect()
}

fn paint(radius: f32, flatness: f32, strength: f32) -> NodeKind {
    NodeKind::Paint {
        radius,
        flatness,
        strength,
    }
}

fn run(kind: NodeKind, w: u32, h: u32, pixels: &[Rgba]) -> Vec<Rgba> {
    let c = compositor().expect("a Vulkan device (llvmpipe)");
    let mut graph = Graph::empty();
    let source = graph.add(NodeKind::Source { name: "a".into() });
    let node = graph.add(kind);
    graph.connect(node, 0, source).unwrap();
    let output = graph.add(NodeKind::Output);
    graph.connect(output, 0, node).unwrap();
    let flat: Vec<f32> = pixels.iter().flatten().copied().collect();
    let source = SourceImage {
        name: "a",
        size: [w, h],
        rgba: &flat,
    };
    let out = c
        .evaluate(&graph, &[source])
        .unwrap()
        .read_linear()
        .unwrap();
    out.chunks(4).map(|p| [p[0], p[1], p[2], p[3]]).collect()
}

/// The filter the documentation describes, in double precision.
fn reference(
    pixels: &[Rgba],
    w: u32,
    h: u32,
    radius: f64,
    flatness: f64,
    strength: f64,
) -> Vec<Rgba> {
    let compressed = |p: &Rgba| {
        let l = (0.2126 * p[0] as f64 + 0.7152 * p[1] as f64 + 0.0722 * p[2] as f64).max(0.0);
        l / (1.0 + l)
    };
    let reach = radius.ceil() as i32;
    let sigma = (radius * 0.5).max(1e-3);
    let sectors = 8usize;
    let mut out = Vec::new();
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let centre = pixels[(y as u32 * w + x as u32) as usize];
            let mut weight = [0.0f64; 8];
            let mut colour = [[0.0f64; 3]; 8];
            let mut mean = [0.0f64; 8];
            let mut square = [0.0f64; 8];
            let mut add = |s: usize, w: f64, c: &Rgba, l: f64| {
                weight[s] += w;
                for k in 0..3 {
                    colour[s][k] += w * c[k] as f64;
                }
                mean[s] += w * l;
                square[s] += w * l * l;
            };
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    let d2 = (dx * dx + dy * dy) as f64;
                    if d2 > radius * radius {
                        continue;
                    }
                    let g = (-d2 / (2.0 * sigma * sigma)).exp();
                    let (sx, sy) = (
                        (x + dx).clamp(0, w as i32 - 1),
                        (y + dy).clamp(0, h as i32 - 1),
                    );
                    let c = pixels[(sy as u32 * w + sx as u32) as usize];
                    let l = compressed(&c);
                    if dx == 0 && dy == 0 {
                        for s in 0..sectors {
                            add(s, g / sectors as f64, &c, l);
                        }
                        continue;
                    }
                    let mut a =
                        (dy as f64).atan2(dx as f64) / std::f64::consts::TAU * sectors as f64;
                    if a < 0.0 {
                        a += sectors as f64;
                    }
                    let lower = a.floor();
                    let f = a - lower;
                    let s0 = lower as usize % sectors;
                    add(s0, g * (1.0 - f), &c, l);
                    add((s0 + 1) % sectors, g * f, &c, l);
                }
            }
            let variance: Vec<f64> = (0..sectors)
                .map(|s| {
                    let m = mean[s] / weight[s];
                    (square[s] / weight[s] - m * m).max(0.0) + 1e-4
                })
                .collect();
            let calmest = variance.iter().cloned().fold(f64::MAX, f64::min);
            let mut total = 0.0;
            let mut painted = [0.0f64; 3];
            for s in 0..sectors {
                let a = (-0.5 * flatness * (variance[s] / calmest).ln()).exp();
                total += a;
                for k in 0..3 {
                    painted[k] += a * colour[s][k] / weight[s];
                }
            }
            let mix = |k: usize| {
                let p = painted[k] / total;
                (centre[k] as f64 + (p - centre[k] as f64) * strength) as f32
            };
            out.push([mix(0), mix(1), mix(2), centre[3]]);
        }
    }
    out
}

fn assert_close(got: &[Rgba], want: &[Rgba], w: u32, what: &str) {
    let mut worst = 0.0f32;
    for (i, (g, e)) in got.iter().zip(want).enumerate() {
        for k in 0..4 {
            let allowed = 2.5e-3 + 2.5e-3 * e[k].abs();
            let off = (g[k] - e[k]).abs();
            assert!(
                off <= allowed,
                "{what}: pixel ({}, {}) channel {k}: {} != {}",
                i as u32 % w,
                i as u32 / w,
                g[k],
                e[k]
            );
            worst = worst.max(off);
        }
    }
    eprintln!("{what}: worst difference {worst}");
}

/// Values in sixty-fourths: exact in half floats, so the processor sees what the GPU does.
fn q(v: u32) -> f32 {
    (v % 64) as f32 / 64.0 + (v / 64 % 3) as f32 * 0.5
}

/// A busy deterministic picture: stripes, a block, and scattered speckle.
fn busy(x: u32, y: u32) -> Rgba {
    let h = x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663);
    let speckle = if h.is_multiple_of(7) { q(h >> 8) } else { 0.0 };
    let base = if (8..20).contains(&x) && (6..14).contains(&y) {
        1.75
    } else {
        0.25 + (x / 5 % 3) as f32 * 0.125
    };
    [
        base + speckle,
        (base * 0.5) + (y % 4) as f32 * 0.0625,
        q(h >> 4) * 0.5,
        1.0,
    ]
}

const W: u32 = 32;
const H: u32 = 22;

#[test]
fn the_painting_matches_the_filter_worked_out_on_the_processor() {
    let src = image(W, H, busy);
    for (radius, flatness, strength) in [
        (3.0, 8.0, 1.0),
        (5.5, 4.0, 1.0),
        (2.0, 16.0, 0.6),
        (4.0, 0.0, 1.0),
    ] {
        let got = run(paint(radius, flatness, strength), W, H, &src);
        let want = reference(&src, W, H, radius as f64, flatness as f64, strength as f64);
        assert_close(
            &got,
            &want,
            W,
            &format!("radius {radius}, flatness {flatness}, strength {strength}"),
        );
    }
}

#[test]
fn no_radius_or_no_strength_changes_nothing() {
    let src = image(W, H, busy);
    for kind in [
        paint(0.0, 8.0, 1.0),
        paint(6.0, 8.0, 0.0),
        paint(-3.0, 8.0, 1.0),
    ] {
        let got = run(kind.clone(), W, H, &src);
        assert_close(&got, &src, W, &format!("{kind:?}"));
    }
}

#[test]
fn a_flat_image_stays_flat_and_alpha_is_kept() {
    let src = image(16, 12, |_, _| [0.5, 0.25, 4.0, 0.375]);
    for p in run(paint(5.0, 8.0, 1.0), 16, 12, &src) {
        assert_close(&[p], &[[0.5, 0.25, 4.0, 0.375]], 1, "flat");
    }
}

#[test]
fn an_edge_keeps_the_colour_of_its_side_where_a_blur_would_blend_both() {
    let src = image(40, 16, |x, _| {
        if x < 20 {
            [0.25, 0.25, 0.25, 1.0]
        } else {
            [0.75, 0.75, 0.75, 1.0]
        }
    });
    let flat = run(paint(5.0, 16.0, 1.0), 40, 16, &src);
    let blur = run(paint(5.0, 0.0, 1.0), 40, 16, &src);
    for y in [0u32, 8, 15] {
        for x in [18u32, 19, 20, 21] {
            let side = if x < 20 { 0.25 } else { 0.75 };
            let painted = flat[(y * 40 + x) as usize][0];
            let blurred = blur[(y * 40 + x) as usize][0];
            assert!(
                (painted - side).abs() < 0.02,
                "({x}, {y}): painted {painted}, side {side}"
            );
            assert!(
                (blurred - side).abs() > 0.1,
                "({x}, {y}): a blur should blend, got {blurred}"
            );
        }
    }
}

#[test]
fn noise_is_smoothed_into_patches() {
    let src = image(48, 32, |x, y| {
        let h = x.wrapping_mul(2_654_435_761) ^ y.wrapping_mul(40_503).rotate_left(7);
        let v = 0.5 + (q(h >> 5) - 0.5) * 0.25;
        [v, v, v, 1.0]
    });
    let spread = |pixels: &[Rgba]| {
        let inner: Vec<f32> = (8..24)
            .flat_map(|y| (8..40).map(move |x| (x, y)))
            .map(|(x, y)| pixels[y * 48 + x][0])
            .collect();
        let mean = inner.iter().sum::<f32>() / inner.len() as f32;
        inner.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / inner.len() as f32
    };
    let out = run(paint(4.0, 8.0, 1.0), 48, 32, &src);
    assert!(
        spread(&out) < spread(&src) * 0.2,
        "{} vs {}",
        spread(&out),
        spread(&src)
    );
}

#[test]
fn bright_patches_keep_their_light() {
    let src = image(40, 24, |x, y| {
        if (10..30).contains(&x) && (6..18).contains(&y) {
            [80.0, 40.0, 20.0, 1.0]
        } else {
            [0.125; 4]
        }
    });
    let out = run(paint(3.0, 8.0, 1.0), 40, 24, &src);
    for p in &out {
        assert!(p.iter().all(|v| v.is_finite()));
    }
    // Well inside the patch and well outside it, the colours are untouched.
    let inside = out[12 * 40 + 20];
    assert!(
        (inside[0] - 80.0).abs() < 0.5 && (inside[2] - 20.0).abs() < 0.25,
        "{inside:?}"
    );
    let outside = out[2 * 40 + 2];
    assert!((outside[0] - 0.125).abs() < 1e-3, "{outside:?}");
}

#[test]
fn absurd_settings_are_bounded() {
    let src = image(W, H, busy);
    let huge = run(paint(1.0e6, 1.0e6, 7.0), W, H, &src);
    let limit = run(paint(MAX_PAINT_RADIUS, MAX_PAINT_FLATNESS, 1.0), W, H, &src);
    assert_close(&huge, &limit, W, "clamped to the limits");
    let negative = run(paint(4.0, -5.0, 1.0), W, H, &src);
    let blur = run(paint(4.0, 0.0, 1.0), W, H, &src);
    assert_close(&negative, &blur, W, "negative flatness is a blur");
}
