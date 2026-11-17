//! The depth fog and depth of field nodes on the GPU, against values worked out on the processor.

mod common;

use common::compositor;
use space3d_compositor::{Graph, MAX_DOF_RADIUS, NodeKind, SourceImage};

type Rgba = [f32; 4];

fn make(w: u32, h: u32, f: impl Fn(u32, u32) -> Rgba) -> Vec<Rgba> {
    (0..h)
        .flat_map(|y| (0..w).map(|x| (x, y)).collect::<Vec<_>>())
        .map(|(x, y)| f(x, y))
        .collect()
}

fn flat(pixels: &[Rgba]) -> Vec<f32> {
    pixels.iter().flatten().copied().collect()
}

/// A depth pixel: the distance in every colour channel, alpha 1 (seen).
fn seen(d: f32) -> Rgba {
    [d, d, d, 1.0]
}

/// A depth pixel where nothing is seen: distance 0 and alpha 0.
const SKY: Rgba = [0.0, 0.0, 0.0, 0.0];

/// A reproducible pseudo-random number in `0..1` from two coordinates, a multiple of 1/64 so
/// that it survives the half-float textures exactly.
fn noise(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ 0x9e37_79b9;
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    (((h ^ (h >> 16)) >> 8) as f32 / 16_777_216.0 * 64.0).floor() / 64.0
}

/// Runs `kind` on `image` and `depth` (`None` = the second input is left empty).
fn run(kind: NodeKind, w: u32, h: u32, image: &[Rgba], depth: Option<&[Rgba]>) -> Vec<Rgba> {
    let c = compositor().expect("a Vulkan device (llvmpipe)");
    let (image, depth_values) = (flat(image), depth.map(flat));
    let mut graph = Graph::empty();
    let a = graph.add(NodeKind::Source {
        name: "image".into(),
    });
    let node = graph.add(kind);
    graph.connect(node, 0, a).unwrap();
    let mut sources = vec![SourceImage {
        name: "image",
        size: [w, h],
        rgba: &image,
    }];
    if let Some(values) = &depth_values {
        let b = graph.add(NodeKind::Source {
            name: "depth".into(),
        });
        graph.connect(node, 1, b).unwrap();
        sources.push(SourceImage {
            name: "depth",
            size: [w, h],
            rgba: values,
        });
    }
    let output = graph.add(NodeKind::Output);
    graph.connect(output, 0, node).unwrap();
    let out = c.evaluate(&graph, &sources).unwrap().read_linear().unwrap();
    out.chunks(4).map(|p| [p[0], p[1], p[2], p[3]]).collect()
}

fn close(a: f32, b: f32, tolerance: f32, what: &str) {
    assert!((a - b).abs() <= tolerance, "{what}: {a} != {b}");
}

fn close_pixels(got: &[Rgba], want: &[Rgba], tolerance: f32, what: &str) {
    assert_eq!(got.len(), want.len());
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        for k in 0..4 {
            let allowed = tolerance * w[k].abs().max(1.0);
            close(
                g[k],
                w[k],
                allowed,
                &format!("{what}: pixel {i} channel {k}"),
            );
        }
    }
}

// ---- depth fog ----

const N: u32 = 33;

fn fog(color: [f32; 3], density: f32, start: f32, sky: f32) -> NodeKind {
    NodeKind::DepthFog {
        color,
        density,
        start,
        sky,
    }
}

/// The fog worked out on the processor.
fn fog_reference(image: Rgba, depth: Rgba, kind: &NodeKind) -> Rgba {
    let NodeKind::DepthFog {
        color,
        density,
        start,
        sky,
    } = *kind
    else {
        unreachable!()
    };
    let keep = if depth[3] > 0.5 {
        (-density * (depth[0] - start).max(0.0)).exp()
    } else {
        1.0 - sky
    };
    [
        image[0] * keep + color[0] * (1.0 - keep),
        image[1] * keep + color[1] * (1.0 - keep),
        image[2] * keep + color[2] * (1.0 - keep),
        image[3],
    ]
}

#[test]
fn fog_follows_the_exponential_of_the_distance_beyond_the_start() {
    let image = make(N, N, |x, y| [x as f32 * 0.1, 40.0 * noise(y, x), 0.5, 0.75]);
    let depth = make(N, N, |x, _| seen(x as f32 * 0.5));
    let kind = fog([0.2, 0.4, 0.8], 0.15, 3.0, 1.0);
    let want: Vec<Rgba> = image
        .iter()
        .zip(&depth)
        .map(|(i, d)| fog_reference(*i, *d, &kind))
        .collect();
    let got = run(kind, N, N, &image, Some(&depth));
    close_pixels(&got, &want, 2e-3, "fog");
    // Before the start nothing changes, whatever the density.
    let near = run(
        fog([1.0, 0.0, 0.0], 5.0, 20.0, 1.0),
        N,
        N,
        &image,
        Some(&depth),
    );
    for (x, y) in [(0, 0), (10, 4), (30, 30)] {
        let i = (y * N + x) as usize;
        assert_eq!(near[i], image[i], "pixel {x},{y} lies before the start");
    }
    // Far away the fog colour takes over, even over a very bright pixel.
    let far = run(
        fog([0.1, 0.2, 0.3], 1.0, 0.0, 1.0),
        N,
        N,
        &make(N, N, |_, _| [50.0, 50.0, 50.0, 1.0]),
        Some(&make(N, N, |_, _| seen(100.0))),
    );
    close_pixels(&far[..1], &[[0.1, 0.2, 0.3, 1.0]], 1e-3, "far");
}

#[test]
fn fog_on_what_the_depth_does_not_see_is_the_sky_share() {
    let image = make(N, N, |_, _| [0.75, 0.5, 0.25, 1.0]);
    let depth = make(N, N, |x, _| if x < 16 { seen(2.0) } else { SKY });
    for sky in [0.0, 0.25, 1.0] {
        let kind = fog([0.0, 0.0, 1.0], 0.0, 0.0, sky);
        let got = run(kind.clone(), N, N, &image, Some(&depth));
        // Density 0: the seen part is untouched, the sky is blended by its share.
        assert_eq!(got[0], [0.75, 0.5, 0.25, 1.0]);
        let want = fog_reference([0.75, 0.5, 0.25, 1.0], SKY, &kind);
        close_pixels(&got[20..21], &[want], 1e-3, &format!("sky {sky}"));
    }
}

#[test]
fn a_fog_or_a_blur_without_a_depth_input_leaves_the_image_alone() {
    let image = make(N, N, |x, y| [noise(x, y), noise(y, x), 0.5, 1.0]);
    for kind in [
        fog([1.0, 0.0, 0.0], 1.0, 0.0, 1.0),
        NodeKind::DepthOfField {
            focus: 5.0,
            aperture: 6.0,
        },
    ] {
        assert_eq!(run(kind, N, N, &image, None), image);
    }
}

// ---- depth of field ----

fn dof(focus: f32, aperture: f32) -> NodeKind {
    NodeKind::DepthOfField { focus, aperture }
}

/// The depth of field worked out on the processor: the same gather, pixel by pixel.
fn dof_reference(
    w: u32,
    h: u32,
    image: &[Rgba],
    depth: &[Rgba],
    focus: f32,
    aperture: f32,
) -> Vec<Rgba> {
    let aperture = aperture.clamp(0.0, MAX_DOF_RADIUS);
    let coc = |p: Rgba| {
        if p[3] > 0.5 {
            (aperture * (p[0] - focus).abs() / p[0].max(1e-6)).min(aperture)
        } else {
            aperture
        }
    };
    let distance = |p: Rgba| if p[3] > 0.5 { p[0] } else { f32::MAX };
    let reach = aperture.ceil() as i32;
    let mut out = Vec::new();
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let here_index = (y as u32 * w + x as u32) as usize;
            let (here_distance, here_blur) = (distance(depth[here_index]), coc(depth[here_index]));
            let (mut sum, mut total) = ([0.0_f64; 3], 0.0_f64);
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    let (sx, sy) = (x + dx, y + dy);
                    if sx < 0 || sy < 0 || sx >= w as i32 || sy >= h as i32 {
                        continue;
                    }
                    let i = (sy as u32 * w + sx as u32) as usize;
                    let mut blur = coc(depth[i]);
                    if distance(depth[i]) > here_distance {
                        blur = blur.min(here_blur);
                    }
                    let r = ((dx * dx + dy * dy) as f32).sqrt();
                    let cover = (blur - r + 0.5).clamp(0.0, 1.0);
                    if cover <= 0.0 {
                        continue;
                    }
                    let weight = (cover / (blur * blur).max(1.0)) as f64;
                    for k in 0..3 {
                        sum[k] += weight * image[i][k] as f64;
                    }
                    total += weight;
                }
            }
            let here = image[(y as u32 * w + x as u32) as usize];
            out.push([
                (sum[0] / total) as f32,
                (sum[1] / total) as f32,
                (sum[2] / total) as f32,
                here[3],
            ]);
        }
    }
    out
}

#[test]
fn depth_of_field_matches_the_gather_worked_out_on_the_processor() {
    let image = make(N, N, |x, y| {
        [noise(x, y), noise(y, x), 4.0 * noise(x, x + y), 0.75]
    });
    // A tilted floor, a near block, and a patch of sky.
    let depth = make(N, N, |x, y| {
        if (4..12).contains(&x) && (4..12).contains(&y) {
            seen(2.0)
        } else if x > 24 && y < 8 {
            SKY
        } else {
            seen(6.0 + y as f32 * 0.75)
        }
    });
    for (focus, aperture) in [(12.0, 5.0), (3.0, 3.5), (20.0, 8.0)] {
        let want = dof_reference(N, N, &image, &depth, focus, aperture);
        let got = run(dof(focus, aperture), N, N, &image, Some(&depth));
        close_pixels(
            &got,
            &want,
            3e-3,
            &format!("focus {focus}, aperture {aperture}"),
        );
    }
}

#[test]
fn what_lies_at_the_focus_distance_stays_exactly_sharp() {
    let image = make(N, N, |x, y| [noise(x, y), noise(y, x), 0.5, 1.0]);
    let depth = make(N, N, |_, _| seen(7.0));
    assert_eq!(run(dof(7.0, 12.0), N, N, &image, Some(&depth)), image);
    // And so does everything when the blur is switched off.
    let varied = make(N, N, |x, _| seen(1.0 + x as f32));
    assert_eq!(run(dof(7.0, 0.0), N, N, &image, Some(&varied)), image);
}

#[test]
fn a_flat_image_stays_flat_whatever_the_blur() {
    let image = make(N, N, |_, _| [0.5, 0.25, 2.0, 1.0]);
    let depth = make(N, N, |x, y| if x > y { SKY } else { seen(1.0 + x as f32) });
    for p in run(dof(5.0, 6.0), N, N, &image, Some(&depth)) {
        close_pixels(&[p], &[[0.5, 0.25, 2.0, 1.0]], 2e-3, "flat");
    }
}

#[test]
fn a_sharp_foreground_does_not_smear_onto_a_blurred_background() {
    // A green square in focus (distance 5) over a red wall far behind it (distance 50).
    let inside = |x: u32, y: u32| (12..21).contains(&x) && (12..21).contains(&y);
    let image = make(N, N, |x, y| {
        if inside(x, y) {
            [0.0, 1.0, 0.0, 1.0]
        } else {
            [1.0, 0.0, 0.0, 1.0]
        }
    });
    let depth = make(N, N, |x, y| seen(if inside(x, y) { 5.0 } else { 50.0 }));
    let got = run(dof(5.0, 6.0), N, N, &image, Some(&depth));
    for y in 0..N {
        for x in 0..N {
            let p = got[(y * N + x) as usize];
            if inside(x, y) {
                assert_eq!(p, [0.0, 1.0, 0.0, 1.0], "the square stays sharp at {x},{y}");
            } else {
                assert_eq!(p[1], 0.0, "no green leaks onto the wall at {x},{y}");
            }
        }
    }
}

#[test]
fn a_blurred_foreground_spreads_over_the_sharp_background_behind_it() {
    // A bright point very near the camera over a sharp wall at the focus distance.
    let image = make(N, N, |x, y| {
        if (x, y) == (16, 16) {
            [100.0, 100.0, 100.0, 1.0]
        } else {
            [0.0, 0.0, 0.0, 1.0]
        }
    });
    let depth = make(N, N, |x, y| {
        seen(if (x, y) == (16, 16) { 1.0 } else { 10.0 })
    });
    let got = run(dof(10.0, 4.0), N, N, &image, Some(&depth));
    // Near the focus the point's blur is the full aperture: a disc of radius 4 around it.
    let at = |x: u32, y: u32| got[(y * N + x) as usize][0];
    assert!(at(19, 16) > 0.0 && at(16, 13) > 0.0 && at(18, 18) > 0.0);
    assert_eq!(at(21, 16), 0.0);
    assert_eq!(at(16, 22), 0.0);
    // On the sharp pixel the disc weighs 1/16 (its area) against 1/2 (the pixel itself, whose
    // own disc is a single pixel): 100 * (1/16) / (1/16 + 1/2).
    close(at(19, 16), 100.0 / 9.0, 0.02, "the disc over the wall");
}

#[test]
fn nothing_seen_blurs_like_infinity_and_the_reach_is_bounded() {
    let image = make(N, N, |x, y| {
        if (x, y) == (16, 16) {
            [64.0, 64.0, 64.0, 1.0]
        } else {
            [0.0, 0.0, 0.0, 1.0]
        }
    });
    let depth = make(N, N, |_, _| SKY);
    let got = run(dof(10.0, 3.0), N, N, &image, Some(&depth));
    let at = |x: u32, y: u32| got[(y * N + x) as usize][0];
    // A disc of radius 3: the same value inside, nothing outside.
    assert!(at(16, 16) > 1.0);
    close(at(16, 16), at(18, 16), 1e-3, "flat disc");
    close(at(16, 16), at(16, 14), 1e-3, "round disc");
    // On the rim itself the soft edge gives half the weight.
    close(at(16, 13), 0.5 * at(16, 16), 1e-3, "soft rim");
    assert_eq!(at(16, 20), 0.0);
    assert_eq!(at(20, 20), 0.0);
    // An aperture beyond the maximum is the maximum.
    let wide = make(N, N, |x, y| [noise(x, y), 0.0, 0.0, 1.0]);
    let sky = make(N, N, |_, _| SKY);
    assert_eq!(
        run(dof(10.0, 1000.0), N, N, &wide, Some(&sky)),
        run(dof(10.0, MAX_DOF_RADIUS), N, N, &wide, Some(&sky)),
    );
}
