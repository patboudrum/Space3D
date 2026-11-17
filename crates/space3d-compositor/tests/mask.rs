//! Blend modes, the mix's mask and the identifier mask on the GPU, against values worked out on
//! the processor.

mod common;

use common::compositor;
use space3d_compositor::{
    BlendMode, Graph, MAX_MASK_SOFTNESS, NodeKind, SourceImage, decode_id, encode_id,
};

type Rgba = [f32; 4];

fn flat(pixels: &[Rgba]) -> Vec<f32> {
    pixels.iter().flatten().copied().collect()
}

/// Evaluates a graph made of the sources `images` (named, all of size `w` x `h`) feeding `node`
/// (in input order, `None` = left empty), then an output.
fn run(node: NodeKind, w: u32, h: u32, images: &[(&str, Option<&[Rgba]>)]) -> Vec<Rgba> {
    let c = compositor().expect("a Vulkan device (llvmpipe)");
    let data: Vec<Option<Vec<f32>>> = images.iter().map(|(_, v)| v.map(flat)).collect();
    let mut graph = Graph::empty();
    let target = graph.add(node);
    let mut sources = Vec::new();
    for (slot, ((name, _), values)) in images.iter().zip(&data).enumerate() {
        let Some(values) = values else { continue };
        let source = graph.add(NodeKind::Source {
            name: (*name).into(),
        });
        graph.connect(target, slot, source).unwrap();
        sources.push(SourceImage {
            name,
            size: [w, h],
            rgba: values,
        });
    }
    let output = graph.add(NodeKind::Output);
    graph.connect(output, 0, target).unwrap();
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

/// A reproducible pseudo-random number in `0..1` from two numbers, a multiple of 1/64 so that
/// it survives the half-float textures exactly.
fn noise(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ 0x9e37_79b9;
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    (((h ^ (h >> 16)) >> 8) as f32 / 16_777_216.0 * 64.0).floor() / 64.0
}

// ---- blend modes ----

fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

/// The blend of one channel, as the documentation of [`BlendMode`] words it.
fn blend(mode: BlendMode, a: f32, b: f32) -> f32 {
    let (ca, cb) = (clamp01(a), clamp01(b));
    let excess = (a - 1.0).max(0.0);
    match mode {
        BlendMode::Mix => b,
        BlendMode::Add => a + b,
        BlendMode::Multiply => a * b,
        BlendMode::Screen => 1.0 - (1.0 - a) * (1.0 - cb),
        BlendMode::Subtract => (a - b).max(0.0),
        BlendMode::Difference => (a - b).abs(),
        BlendMode::Darken => a.min(b),
        BlendMode::Lighten => a.max(b),
        BlendMode::Overlay => {
            let v = if ca < 0.5 {
                2.0 * ca * cb
            } else {
                1.0 - 2.0 * (1.0 - ca) * (1.0 - cb)
            };
            v + excess
        }
        BlendMode::SoftLight => (1.0 - 2.0 * cb) * ca * ca + 2.0 * cb * ca + excess,
    }
}

const W: u32 = 16;
const H: u32 = 12;

/// Two images with values from black to well beyond 1 (the HDR range).
fn pair() -> (Vec<Rgba>, Vec<Rgba>) {
    let make = |seed: u32, scale: f32| -> Vec<Rgba> {
        (0..W * H)
            .map(|i| {
                let (x, y) = (i % W, i / W);
                [
                    noise(x, y + seed) * scale,
                    noise(x + 50, y + seed) * scale,
                    noise(x, y + 70 + seed) * scale,
                    noise(x + 9, y + 9 + seed),
                ]
            })
            .collect()
    };
    (make(0, 3.0), make(200, 2.0))
}

#[test]
fn every_blend_mode_matches_its_formula_with_and_without_the_factor() {
    let (a, b) = pair();
    for mode in BlendMode::ALL {
        for factor in [1.0_f32, 0.5, 0.0] {
            let got = run(
                NodeKind::Mix { mode, factor },
                W,
                H,
                &[("a", Some(&a)), ("b", Some(&b)), ("m", None)],
            );
            let want: Vec<Rgba> = a
                .iter()
                .zip(&b)
                .map(|(a, b)| {
                    let mut out = [0.0; 4];
                    for k in 0..3 {
                        out[k] = a[k] + (blend(mode, a[k], b[k]) - a[k]) * factor;
                    }
                    out[3] = a[3] + (b[3] - a[3]) * factor;
                    out
                })
                .collect();
            close_pixels(&got, &want, 2e-3, &format!("{mode:?} at {factor}"));
        }
    }
}

#[test]
fn the_modes_differ_from_one_another() {
    // A guard for the test above: a shader that mixed up two modes would still pass if every
    // formula gave the same numbers on the data.
    let (a, b) = pair();
    let results: Vec<Vec<Rgba>> = BlendMode::ALL
        .iter()
        .map(|&mode| {
            run(
                NodeKind::Mix { mode, factor: 1.0 },
                W,
                H,
                &[("a", Some(&a)), ("b", Some(&b)), ("m", None)],
            )
        })
        .collect();
    for i in 0..results.len() {
        for j in i + 1..results.len() {
            let apart = results[i]
                .iter()
                .zip(&results[j])
                .filter(|(p, q)| (p[0] - q[0]).abs() > 0.05)
                .count();
            assert!(
                apart > 20,
                "{:?} and {:?} look alike",
                BlendMode::ALL[i],
                BlendMode::ALL[j]
            );
        }
    }
}

#[test]
fn the_mask_scales_the_factor_pixel_by_pixel_by_its_luminance() {
    let (a, b) = pair();
    // A grey ramp along x, then a red-only strip (luminance 0.2126) on the last row.
    let mask: Vec<Rgba> = (0..W * H)
        .map(|i| {
            let (x, y) = (i % W, i / W);
            if y == H - 1 {
                [1.0, 0.0, 0.0, 1.0]
            } else {
                let v = x as f32 / (W - 1) as f32;
                [v, v, v, 1.0]
            }
        })
        .collect();
    for (mode, factor) in [(BlendMode::Mix, 1.0_f32), (BlendMode::Multiply, 0.75)] {
        let got = run(
            NodeKind::Mix { mode, factor },
            W,
            H,
            &[("a", Some(&a)), ("b", Some(&b)), ("m", Some(&mask))],
        );
        let want: Vec<Rgba> = (0..(W * H) as usize)
            .map(|i| {
                let m = mask[i];
                let weight = factor * (0.2126 * m[0] + 0.7152 * m[1] + 0.0722 * m[2]);
                let mut out = [0.0; 4];
                for k in 0..3 {
                    out[k] = a[i][k] + (blend(mode, a[i][k], b[i][k]) - a[i][k]) * weight;
                }
                out[3] = a[i][3] + (b[i][3] - a[i][3]) * weight;
                out
            })
            .collect();
        close_pixels(&got, &want, 3e-3, &format!("{mode:?} masked"));
    }
}

#[test]
fn a_black_mask_leaves_the_base_and_a_white_one_applies_everywhere() {
    let (a, b) = pair();
    let kind = NodeKind::Mix {
        mode: BlendMode::Mix,
        factor: 1.0,
    };
    let black = vec![[0.0, 0.0, 0.0, 1.0]; (W * H) as usize];
    let white = vec![[1.0, 1.0, 1.0, 1.0]; (W * H) as usize];
    let kept = run(
        kind.clone(),
        W,
        H,
        &[("a", Some(&a)), ("b", Some(&b)), ("m", Some(&black))],
    );
    close_pixels(&kept, &a, 1e-3, "black mask");
    let all = run(
        kind.clone(),
        W,
        H,
        &[("a", Some(&a)), ("b", Some(&b)), ("m", Some(&white))],
    );
    close_pixels(&all, &b, 1e-3, "white mask");
    // No mask at all is not a black mask: the layer applies everywhere.
    let none = run(kind, W, H, &[("a", Some(&a)), ("b", Some(&b)), ("m", None)]);
    close_pixels(&none, &b, 1e-3, "no mask");
}

#[test]
fn a_mix_saved_with_two_inputs_still_reads_and_gains_an_empty_mask() {
    let mut graph = Graph::empty();
    let mix = graph.add(NodeKind::Mix {
        mode: BlendMode::Screen,
        factor: 0.5,
    });
    // The file as it was before the mask: two inputs.
    let mut file: serde_json::Value = serde_json::from_str(&graph.to_json()).unwrap();
    let inputs = &mut file["graph"]["nodes"][0]["inputs"];
    assert_eq!(inputs.as_array().unwrap().len(), 3);
    inputs.as_array_mut().unwrap().pop();
    let old = file.to_string();
    let read = Graph::from_json(&old).unwrap();
    assert_eq!(read.node(mix).unwrap().inputs, vec![None, None, None]);
    assert_eq!(read, graph);
}

// ---- identifier mask ----

fn id_pixels(w: u32, h: u32, f: impl Fn(u32, u32) -> u32) -> Vec<Rgba> {
    (0..w * h)
        .map(|i| {
            let [r, g, b] = encode_id(f(i % w, i / w));
            [r, g, b, 1.0]
        })
        .collect()
}

fn mask_of(kind: NodeKind, w: u32, h: u32, ids: &[Rgba]) -> Vec<f32> {
    run(kind, w, h, &[("id", Some(ids))])
        .iter()
        .map(|p| p[0])
        .collect()
}

#[test]
fn ids_survive_the_half_float_round_trip_for_every_byte_pattern() {
    // Ids a byte apart, across byte boundaries, above 2048 (where half floats stop counting
    // integers) and at the top of the 24 bits.
    let ids = [
        0_u32,
        1,
        2,
        254,
        255,
        256,
        257,
        2047,
        2048,
        2049,
        4097,
        65_535,
        65_536,
        65_537,
        1_000_003,
        0x00AB_CDEF,
        0x00FF_FFFE,
        0x00FF_FFFF,
    ];
    for id in ids {
        assert_eq!(decode_id(encode_id(id)), id, "the helpers agree on {id}");
    }
    let w = ids.len() as u32;
    let image = id_pixels(w, 1, |x, _| ids[x as usize]);
    for (k, &wanted) in ids.iter().enumerate() {
        let mask = mask_of(NodeKind::id_mask(wanted), w, 1, &image);
        for (x, m) in mask.iter().enumerate() {
            let want = if x == k { 1.0 } else { 0.0 };
            close(*m, want, 1e-3, &format!("mask of {wanted} at {x}"));
        }
    }
}

#[test]
fn a_mask_selects_exactly_the_pixels_of_one_object_and_can_be_inverted() {
    let (w, h) = (24, 16);
    // Three objects side by side, the sky (0) on the last row.
    let image = id_pixels(w, h, |x, y| if y == h - 1 { 0 } else { 5 + x / 8 });
    for wanted in [5, 6, 7, 0] {
        for invert in [false, true] {
            let kind = NodeKind::IdMask {
                id: wanted,
                softness: 0.0,
                invert,
            };
            let mask = mask_of(kind, w, h, &image);
            for (i, m) in mask.iter().enumerate() {
                let (x, y) = (i as u32 % w, i as u32 / w);
                let id = if y == h - 1 { 0 } else { 5 + x / 8 };
                let want = f32::from((id == wanted) != invert);
                close(
                    *m,
                    want,
                    1e-3,
                    &format!("object {wanted} invert {invert} at {x},{y}"),
                );
            }
        }
    }
    // The result is a plain grey picture, opaque.
    let grey = run(NodeKind::id_mask(6), w, h, &[("id", Some(&image))]);
    assert!(
        grey.iter()
            .all(|p| p[0] == p[1] && p[1] == p[2] && p[3] == 1.0)
    );
}

#[test]
fn a_soft_edge_matches_a_reference_and_keeps_the_inside_and_the_outside() {
    let (w, h) = (31, 21);
    // One rectangle (id 9) on the sky, away from the borders.
    let object = |x: u32, y: u32| (10..21).contains(&x) && (6..15).contains(&y);
    let image = id_pixels(w, h, |x, y| if object(x, y) { 9 } else { 0 });
    for softness in [0.0_f32, 1.0, 2.5, 5.0] {
        let kind = NodeKind::IdMask {
            id: 9,
            softness,
            invert: false,
        };
        let got = mask_of(kind, w, h, &image);
        let reach = softness.ceil() as i32;
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                let (mut sum, mut total) = (0.0_f32, 0.0_f32);
                for dy in -reach..=reach {
                    for dx in -reach..=reach {
                        let (px, py) = (x + dx, y + dy);
                        if px < 0 || py < 0 || px >= w as i32 || py >= h as i32 {
                            continue;
                        }
                        let d = ((dx * dx + dy * dy) as f32).sqrt();
                        let weight = (1.0 - d / (softness + 1.0)).max(0.0);
                        total += weight;
                        if object(px as u32, py as u32) {
                            sum += weight;
                        }
                    }
                }
                close(
                    got[(y as u32 * w + x as u32) as usize],
                    sum / total,
                    2e-3,
                    &format!("softness {softness} at {x},{y}"),
                );
            }
        }
    }
    // Far inside it is white, far outside black; on the edge it is in between.
    let soft = mask_of(
        NodeKind::IdMask {
            id: 9,
            softness: 3.0,
            invert: false,
        },
        w,
        h,
        &image,
    );
    let at = |x: u32, y: u32| soft[(y * w + x) as usize];
    close(at(15, 10), 1.0, 1e-3, "inside");
    close(at(2, 2), 0.0, 1e-3, "outside");
    assert!(at(10, 10) > 0.2 && at(10, 10) < 0.9, "edge {}", at(10, 10));
}

#[test]
fn the_softness_is_bounded() {
    // A huge value does not hang or fail: it is capped like the editor's slider.
    let image = id_pixels(8, 8, |x, _| x % 2);
    let capped = mask_of(
        NodeKind::IdMask {
            id: 1,
            softness: 1.0e6,
            invert: false,
        },
        8,
        8,
        &image,
    );
    let limit = mask_of(
        NodeKind::IdMask {
            id: 1,
            softness: MAX_MASK_SOFTNESS,
            invert: false,
        },
        8,
        8,
        &image,
    );
    assert_eq!(capped, limit);
}

#[test]
fn an_empty_identifier_input_reads_as_the_sky() {
    // Object 3 is nowhere, the sky (0) everywhere: shown as a mix that lays white over black
    // where the mask is white.
    for (id, want) in [(3, 0.0), (0, 1.0)] {
        let black = vec![[0.0, 0.0, 0.0, 1.0]; 16];
        let white = vec![[1.0, 1.0, 1.0, 1.0]; 16];
        let c = compositor().expect("a Vulkan device (llvmpipe)");
        let (black_f, white_f) = (flat(&black), flat(&white));
        let mut graph = Graph::empty();
        let base = graph.add(NodeKind::Source { name: "a".into() });
        let layer = graph.add(NodeKind::Source { name: "b".into() });
        let mask = graph.add(NodeKind::id_mask(id));
        let mix = graph.add(NodeKind::Mix {
            mode: BlendMode::Mix,
            factor: 1.0,
        });
        let output = graph.add(NodeKind::Output);
        graph.connect(mix, 0, base).unwrap();
        graph.connect(mix, 1, layer).unwrap();
        graph.connect(mix, 2, mask).unwrap();
        graph.connect(output, 0, mix).unwrap();
        let sources = [
            SourceImage {
                name: "a",
                size: [4, 4],
                rgba: &black_f,
            },
            SourceImage {
                name: "b",
                size: [4, 4],
                rgba: &white_f,
            },
        ];
        let out = c.evaluate(&graph, &sources).unwrap().read_linear().unwrap();
        assert!(out.chunks(4).all(|p| p[0] == want), "object {id}: {out:?}");
    }
}

#[test]
fn an_object_mask_drives_a_masked_mix_in_a_graph() {
    // The use that matters: brighten one object only.
    let (w, h) = (20, 10);
    let ids = id_pixels(w, h, |x, _| if x < 10 { 4 } else { 8 });
    let picture: Vec<Rgba> = vec![[0.25, 0.25, 0.25, 1.0]; (w * h) as usize];
    let white: Vec<Rgba> = vec![[2.0, 2.0, 2.0, 1.0]; (w * h) as usize];
    let c = compositor().expect("a Vulkan device (llvmpipe)");
    let (ids_f, picture_f, white_f) = (flat(&ids), flat(&picture), flat(&white));
    let mut graph = Graph::empty();
    let id_source = graph.add(NodeKind::Source { name: "id".into() });
    let base = graph.add(NodeKind::Source {
        name: "image".into(),
    });
    let layer = graph.add(NodeKind::Source {
        name: "white".into(),
    });
    let mask = graph.add(NodeKind::id_mask(8));
    let mix = graph.add(NodeKind::Mix {
        mode: BlendMode::Add,
        factor: 1.0,
    });
    let output = graph.add(NodeKind::Output);
    graph.connect(mask, 0, id_source).unwrap();
    graph.connect(mix, 0, base).unwrap();
    graph.connect(mix, 1, layer).unwrap();
    graph.connect(mix, 2, mask).unwrap();
    graph.connect(output, 0, mix).unwrap();
    let sources = [
        SourceImage {
            name: "id",
            size: [w, h],
            rgba: &ids_f,
        },
        SourceImage {
            name: "image",
            size: [w, h],
            rgba: &picture_f,
        },
        SourceImage {
            name: "white",
            size: [w, h],
            rgba: &white_f,
        },
    ];
    let out = c.evaluate(&graph, &sources).unwrap().read_linear().unwrap();
    for (i, p) in out.chunks(4).enumerate() {
        let x = i as u32 % w;
        let want = if x < 10 { 0.25 } else { 2.25 };
        close(p[0], want, 2e-3, &format!("pixel {x}"));
    }
}
