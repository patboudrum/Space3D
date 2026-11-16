//! The lens and film nodes on the GPU, against values worked out on the processor.

mod common;

use common::compositor;
use space3d_compositor::{Graph, NodeKind, SourceImage};

/// A `w`×`h` image of RGBA pixels from `f(x, y)`.
fn image(w: u32, h: u32, f: impl Fn(u32, u32) -> [f32; 4]) -> Vec<f32> {
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            pixels.extend(f(x, y));
        }
    }
    pixels
}

fn run(kind: NodeKind, w: u32, h: u32, pixels: &[f32]) -> Vec<f32> {
    let c = compositor().expect("a Vulkan device (llvmpipe)");
    let mut graph = Graph::empty();
    let source = graph.add(NodeKind::Source { name: "a".into() });
    let node = graph.add(kind);
    graph.connect(node, 0, source).unwrap();
    let output = graph.add(NodeKind::Output);
    graph.connect(output, 0, node).unwrap();
    let source = SourceImage {
        name: "a",
        size: [w, h],
        rgba: pixels,
    };
    c.evaluate(&graph, &[source])
        .unwrap()
        .read_linear()
        .unwrap()
}

fn at(pixels: &[f32], w: u32, x: u32, y: u32) -> [f32; 4] {
    let i = ((y * w + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

fn close(a: f32, b: f32, tolerance: f32, what: &str) {
    assert!((a - b).abs() <= tolerance, "{what}: {a} != {b}");
}

// ---- vignette ----

const N: u32 = 65;

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn vignette(strength: f32, radius: f32) -> NodeKind {
    NodeKind::Vignette { strength, radius }
}

#[test]
fn a_vignette_darkens_by_the_stops_asked_towards_the_corners() {
    let white = image(N, N, |_, _| [1.0, 0.5, 0.25, 0.75]);
    let out = run(vignette(2.0, 0.4), N, N, &white);
    // The centre pixel lies exactly at the centre: untouched, alpha too.
    assert_eq!(at(&out, N, 32, 32), [1.0, 0.5, 0.25, 0.75]);
    for (x, y) in [
        (0, 0),
        (64, 0),
        (0, 64),
        (64, 64),
        (10, 5),
        (50, 20),
        (32, 2),
    ] {
        let half = N as f32 / 2.0;
        let d = ((x as f32 + 0.5 - half).hypot(y as f32 + 0.5 - half)) / (half * 2f32.sqrt());
        let gain = (-2.0 * smoothstep(0.4, 1.0, d)).exp2();
        let p = at(&out, N, x, y);
        close(p[0], gain, 2e-3, &format!("red at {x},{y}"));
        close(p[1], 0.5 * gain, 2e-3, &format!("green at {x},{y}"));
        assert_eq!(p[3], 0.75, "alpha is kept");
    }
    // Inside the radius nothing changes.
    close(at(&out, N, 32 + 10, 32)[0], 1.0, 1e-3, "inside the radius");
}

#[test]
fn a_vignette_is_symmetric_and_grows_outwards_and_a_negative_one_lightens() {
    let grey = image(N, N, |_, _| [0.5, 0.5, 0.5, 1.0]);
    let out = run(vignette(1.5, 0.2), N, N, &grey);
    let row: Vec<f32> = (0..N).map(|x| at(&out, N, x, 10)[0]).collect();
    for x in 0..N as usize {
        close(row[x], row[N as usize - 1 - x], 1e-3, "left-right symmetry");
    }
    for x in 1..=32 {
        assert!(row[x] >= row[x - 1] - 1e-4, "darker towards the edge");
    }
    assert!(row[0] < row[32] * 0.6);
    let lighter = run(vignette(-1.0, 0.2), N, N, &grey);
    assert!(
        at(&lighter, N, 0, 0)[0] > 0.9,
        "a negative strength lightens"
    );
    let none = run(vignette(0.0, 0.2), N, N, &grey);
    close(at(&none, N, 0, 0)[0], 0.5, 1e-3, "strength 0");
}

#[test]
fn a_vignette_keeps_hdr_values_in_proportion() {
    let bright = image(N, N, |_, _| [40.0, 40.0, 40.0, 1.0]);
    let out = run(vignette(1.0, 0.0), N, N, &bright);
    // The corner loses a stop (nearly: d is just under 1) and keeps its HDR level.
    let corner = at(&out, N, 0, 0)[0];
    assert!((20.0..21.0).contains(&corner), "corner {corner}");
}

// ---- chromatic aberration ----

/// Black with one white pixel at (`x`, `y`).
fn dot(x: u32, y: u32) -> Vec<f32> {
    image(N, N, move |i, j| {
        if (i, j) == (x, y) {
            [1.0, 1.0, 1.0, 1.0]
        } else {
            [0.0, 0.0, 0.0, 1.0]
        }
    })
}

/// The centre of mass, in pixel centres, of one channel of a row.
fn centroid(out: &[f32], y: u32, channel: usize) -> (f32, f32) {
    let (mut sum, mut total) = (0.0, 0.0);
    for x in 0..N {
        let v = at(out, N, x, y)[channel];
        sum += v * (x as f32 + 0.5);
        total += v;
    }
    (sum / total, total)
}

#[test]
fn red_goes_out_and_blue_comes_in_by_the_share_asked() {
    // The dot is 16 pixels right of the centre: red is magnified by 10 %, blue shrunk by 10 %.
    let out = run(
        NodeKind::ChromaticAberration { amount: 0.1 },
        N,
        N,
        &dot(48, 32),
    );
    let centre = 32.5;
    let (red, _) = centroid(&out, 32, 0);
    let (green, _) = centroid(&out, 32, 1);
    let (blue, _) = centroid(&out, 32, 2);
    close(green, 48.5, 1e-3, "green stays");
    close(red, centre + 16.0 / 0.9, 0.2, "red goes out");
    close(blue, centre + 16.0 / 1.1, 0.2, "blue comes in");
    // On the centre row nothing leaves it.
    assert!((0..N).all(|x| at(&out, N, x, 20)[0] == 0.0));
}

#[test]
fn aberration_leaves_the_centre_flat_areas_and_zero_amounts_alone() {
    let flat = image(N, N, |_, _| [0.3, 0.6, 0.9, 0.5]);
    let out = run(NodeKind::ChromaticAberration { amount: 0.05 }, N, N, &flat);
    for (x, y) in [(0, 0), (64, 64), (3, 40), (32, 32)] {
        let p = at(&out, N, x, y);
        for (v, w) in p.iter().zip([0.3, 0.6, 0.9, 0.5]) {
            close(*v, w, 1e-3, &format!("flat at {x},{y}"));
        }
    }
    let centre = run(
        NodeKind::ChromaticAberration { amount: 0.2 },
        N,
        N,
        &dot(32, 32),
    );
    assert_eq!(at(&centre, N, 32, 32), [1.0, 1.0, 1.0, 1.0]);
    let none = run(
        NodeKind::ChromaticAberration { amount: 0.0 },
        N,
        N,
        &dot(48, 20),
    );
    assert_eq!(at(&none, N, 48, 20), [1.0, 1.0, 1.0, 1.0]);
}

// ---- grain ----

fn pcg(v: u32) -> u32 {
    let s = v.wrapping_mul(747796405).wrapping_add(2891336453);
    let w = ((s >> ((s >> 28) + 4)) ^ s).wrapping_mul(277803737);
    (w >> 22) ^ w
}

fn noise(x: u32, y: u32, seed: u32) -> f32 {
    (pcg(x.wrapping_add(pcg(y.wrapping_add(pcg(seed))))) >> 8) as f32 / 16777216.0
}

fn grain(amount: f32, size: f32, seed: u32) -> NodeKind {
    NodeKind::Grain { amount, size, seed }
}

fn mid_grey(side: u32) -> Vec<f32> {
    image(side, side, |_, _| [0.5, 0.5, 0.5, 0.75])
}

#[test]
fn grain_follows_the_formula_pixel_by_pixel_on_any_machine() {
    let out = run(grain(0.3, 1.0, 7), 16, 16, &mid_grey(16));
    for (x, y) in [(0, 0), (1, 0), (5, 3), (15, 15), (9, 12)] {
        let n = noise(x, y, 7) + noise(x, y, 7 ^ 2654435769) - 1.0;
        let p = at(&out, 16, x, y);
        for value in &p[..3] {
            close(*value, 0.5 * (1.0 + 0.3 * n), 1e-3, &format!("{x},{y}"));
        }
        assert_eq!(p[3], 0.75);
    }
}

#[test]
fn grain_has_the_strength_asked_no_bias_and_is_grey() {
    let side = 64;
    let out = run(grain(0.2, 1.0, 3), side, side, &mid_grey(side));
    let gains: Vec<f32> = (0..side * side)
        .map(|i| out[i as usize * 4] / 0.5)
        .collect();
    let mean = gains.iter().sum::<f32>() / gains.len() as f32;
    let var = gains.iter().map(|g| (g - mean).powi(2)).sum::<f32>() / gains.len() as f32;
    close(mean, 1.0, 0.01, "no bias");
    // Triangular noise on [-1, 1] has a variance of 1/6.
    close(var.sqrt(), 0.2 / 6f32.sqrt(), 0.01, "standard deviation");
    assert!(gains.iter().all(|g| (0.799..=1.201).contains(g)), "bounded");
    for px in out.chunks(4) {
        assert_eq!(px[0], px[1], "grey grain");
        assert_eq!(px[1], px[2], "grey grain");
    }
}

#[test]
fn grain_is_repeatable_per_seed_scales_with_the_light_and_zero_is_nothing() {
    let a = run(grain(0.2, 1.0, 5), 32, 32, &mid_grey(32));
    assert_eq!(
        a,
        run(grain(0.2, 1.0, 5), 32, 32, &mid_grey(32)),
        "same seed"
    );
    assert_ne!(
        a,
        run(grain(0.2, 1.0, 6), 32, 32, &mid_grey(32)),
        "other seed"
    );
    let black = image(32, 32, |_, _| [0.0, 0.0, 0.0, 1.0]);
    assert!(
        run(grain(1.0, 1.0, 5), 32, 32, &black)
            .iter()
            .all(|v| *v == 0.0 || *v == 1.0)
    );
    assert_eq!(run(grain(0.0, 1.0, 5), 32, 32, &mid_grey(32)), mid_grey(32));
    // A pixel twice as bright varies twice as much.
    let bright = image(32, 32, |_, _| [1.0, 1.0, 1.0, 0.75]);
    let b = run(grain(0.2, 1.0, 5), 32, 32, &bright);
    for (x, y) in [(3, 4), (20, 9)] {
        close(
            at(&b, 32, x, y)[0],
            2.0 * at(&a, 32, x, y)[0],
            2e-3,
            "proportional",
        );
    }
}

#[test]
fn grains_of_several_pixels_are_blocks() {
    let out = run(grain(0.4, 4.0, 2), 32, 32, &mid_grey(32));
    let first = at(&out, 32, 0, 0);
    for (x, y) in [(1, 0), (3, 3), (0, 2)] {
        assert_eq!(at(&out, 32, x, y), first, "same grain");
    }
    let differing = (1..8).filter(|i| at(&out, 32, i * 4, 0) != first).count();
    assert!(differing >= 5, "neighbouring grains differ");
}

// ---- sharpen ----

fn sharpen(amount: f32, radius: f32) -> NodeKind {
    NodeKind::Sharpen { amount, radius }
}

/// The same unsharp mask along a row on the processor: Gaussian of `sigma`, edge repeated.
fn reference(row: &[f32], amount: f32, sigma: f32) -> Vec<f32> {
    let reach = (3.0 * sigma).ceil() as i32;
    (0..row.len() as i32)
        .map(|x| {
            let (mut sum, mut total) = (0.0, 0.0);
            for k in -reach..=reach {
                let w = (-0.5 * (k * k) as f32 / (sigma * sigma)).exp();
                sum += w * row[(x + k).clamp(0, row.len() as i32 - 1) as usize];
                total += w;
            }
            (row[x as usize] + amount * (row[x as usize] - sum / total)).max(0.0)
        })
        .collect()
}

#[test]
fn sharpening_matches_an_unsharp_mask_worked_out_on_the_processor() {
    let row: Vec<f32> = (0..48u32)
        .map(|x| {
            if x < 20 {
                0.2
            } else if x < 30 {
                0.9
            } else {
                0.1 + 0.02 * (x % 5) as f32
            }
        })
        .collect();
    let pixels = image(48, 6, |x, _| {
        [row[x as usize], row[x as usize] * 0.5, 0.3, 0.5]
    });
    for (amount, radius) in [(0.5, 1.5), (1.5, 2.0), (1.0, 0.75)] {
        let out = run(sharpen(amount, radius), 48, 6, &pixels);
        let want = reference(&row, amount, radius);
        for x in 0..48 {
            let p = at(&out, 48, x, 3);
            close(
                p[0],
                want[x as usize],
                3e-3,
                &format!("{amount}/{radius} at {x}"),
            );
            assert_eq!(p[3], 0.5, "alpha is kept");
        }
    }
}

#[test]
fn sharpening_overshoots_at_an_edge_and_leaves_flat_areas_and_zero_alone() {
    let step = image(48, 8, |x, _| if x < 24 { [0.2; 4] } else { [0.75; 4] });
    let out = run(sharpen(1.0, 1.5), 48, 8, &step);
    assert!(at(&out, 48, 24, 4)[0] > 0.85, "brighter on the bright side");
    assert!(at(&out, 48, 23, 4)[0] < 0.15, "darker on the dark side");
    close(at(&out, 48, 2, 4)[0], 0.2, 2e-3, "flat dark");
    close(at(&out, 48, 45, 4)[0], 0.75, 2e-3, "flat bright");
    let none = run(sharpen(0.0, 1.5), 48, 8, &step);
    close(at(&none, 48, 24, 4)[0], 0.75, 1e-3, "amount 0");
}

#[test]
fn sharpening_never_goes_below_black_on_a_bright_edge_and_its_radius_is_capped() {
    let edge = image(48, 8, |x, _| {
        if x < 24 {
            [0.0, 0.0, 0.0, 1.0]
        } else {
            [40.0, 40.0, 40.0, 1.0]
        }
    });
    let out = run(sharpen(2.0, 1.5), 48, 8, &edge);
    assert!(out.iter().all(|v| *v >= 0.0), "no negative light");
    assert!(at(&out, 48, 24, 4)[0] > 40.0, "the bright side gains");
    let capped = run(sharpen(1.0, 4.0), 48, 8, &edge);
    assert_eq!(
        capped,
        run(sharpen(1.0, 400.0), 48, 8, &edge),
        "radius capped"
    );
}
