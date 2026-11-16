//! GPU evaluation against values computed by hand. Runs on the software Vulkan (`llvmpipe`)
//! first; `SPACE3D_TEST_GPU=1` prefers a real GPU.

use space3d_compositor::{
    BlendMode, CompositeError, Compositor, Graph, NodeId, NodeKind, SourceImage,
};

static INSTANCE: std::sync::OnceLock<wgpu::Instance> = std::sync::OnceLock::new();

fn compositor() -> Option<Compositor> {
    let instance = INSTANCE.get_or_init(|| {
        let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        descriptor.backends = wgpu::Backends::PRIMARY;
        wgpu::Instance::new(descriptor)
    });
    let order: &[bool] = if std::env::var_os("SPACE3D_TEST_GPU").is_some() {
        &[false, true]
    } else {
        &[true, false]
    };
    for &fallback in order {
        let options = wgpu::RequestAdapterOptions {
            force_fallback_adapter: fallback,
            ..Default::default()
        };
        if let Ok(adapter) = pollster::block_on(instance.request_adapter(&options)) {
            eprintln!("adapter: {}", adapter.get_info().name);
            let (device, queue) =
                pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                    .ok()?;
            return Some(Compositor::new(&device, &queue));
        }
    }
    None
}

/// A size that is not a multiple of the workgroup (8) nor of the row alignment of the readback.
const SIZE: [u32; 2] = [13, 7];

/// A varied image; `seed` changes it.
fn image(seed: f32) -> Vec<f32> {
    let mut pixels = Vec::new();
    for y in 0..SIZE[1] {
        for x in 0..SIZE[0] {
            let (x, y) = (x as f32, y as f32);
            pixels.extend([
                0.05 + 0.07 * x + seed,
                0.1 + 0.11 * y,
                0.9 - 0.02 * x + 0.5 * seed,
                0.75,
            ]);
        }
    }
    pixels
}

fn source<'a>(name: &'a str, rgba: &'a [f32]) -> SourceImage<'a> {
    SourceImage {
        name,
        size: SIZE,
        rgba,
    }
}

fn close(got: &[f32], want: &[f32], what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: length");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        let tolerance = 2e-3 * w.abs() + 5e-4;
        assert!(
            (g - w).abs() <= tolerance,
            "{what}: value {i} is {g}, expected {w}"
        );
    }
}

fn luma(p: &[f32]) -> f32 {
    0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]
}

/// `source("a") -> kinds... -> output`.
fn chain(kinds: Vec<NodeKind>) -> Graph {
    let mut graph = Graph::empty();
    let mut last = graph.add(NodeKind::Source { name: "a".into() });
    for kind in kinds {
        let node = graph.add(kind);
        graph.connect(node, 0, last).unwrap();
        last = node;
    }
    let output = graph.add(NodeKind::Output);
    graph.connect(output, 0, last).unwrap();
    graph
}

fn mix_of_two(mode: BlendMode, factor: f32) -> Graph {
    let mut graph = Graph::empty();
    let a = graph.add(NodeKind::Source { name: "a".into() });
    let b = graph.add(NodeKind::Source { name: "b".into() });
    let mix = graph.add(NodeKind::Mix { mode, factor });
    let output = graph.add(NodeKind::Output);
    graph.connect(mix, 0, a).unwrap();
    graph.connect(mix, 1, b).unwrap();
    graph.connect(output, 0, mix).unwrap();
    graph
}

#[test]
fn a_source_straight_to_the_output_comes_back_unchanged() {
    let Some(c) = compositor() else { return };
    let a = image(0.0);
    let result = c.evaluate(&chain(vec![]), &[source("a", &a)]).unwrap();
    assert_eq!(result.size(), SIZE);
    close(&result.read_linear().unwrap(), &a, "identity");
}

#[test]
fn exposure_scales_the_colour_by_two_to_the_stops_and_keeps_alpha() {
    let Some(c) = compositor() else { return };
    let a = image(0.0);
    let graph = chain(vec![NodeKind::Exposure { stops: 1.5 }]);
    let got = c
        .evaluate(&graph, &[source("a", &a)])
        .unwrap()
        .read_linear()
        .unwrap();
    let k = 2.0f32.powf(1.5);
    let want: Vec<f32> = a
        .chunks(4)
        .flat_map(|p| [p[0] * k, p[1] * k, p[2] * k, p[3]])
        .collect();
    close(&got, &want, "exposure");
}

#[test]
fn saturation_zero_is_the_luminance_and_one_is_the_image() {
    let Some(c) = compositor() else { return };
    let a = image(0.0);
    let grey = chain(vec![NodeKind::Saturation { amount: 0.0 }]);
    let got = c
        .evaluate(&grey, &[source("a", &a)])
        .unwrap()
        .read_linear()
        .unwrap();
    let want: Vec<f32> = a
        .chunks(4)
        .flat_map(|p| [luma(p), luma(p), luma(p), p[3]])
        .collect();
    close(&got, &want, "grey");
    let same = chain(vec![NodeKind::Saturation { amount: 1.0 }]);
    let got = c
        .evaluate(&same, &[source("a", &a)])
        .unwrap()
        .read_linear()
        .unwrap();
    close(&got, &a, "unchanged");
    let vivid = chain(vec![NodeKind::Saturation { amount: 2.0 }]);
    let got = c
        .evaluate(&vivid, &[source("a", &a)])
        .unwrap()
        .read_linear()
        .unwrap();
    let want: Vec<f32> = a
        .chunks(4)
        .flat_map(|p| {
            let l = luma(p);
            [2.0 * p[0] - l, 2.0 * p[1] - l, 2.0 * p[2] - l, p[3]]
        })
        .collect();
    close(&got, &want, "vivid");
}

#[test]
fn every_blend_mode_matches_its_formula() {
    let Some(c) = compositor() else { return };
    let (a, b) = (image(0.0), image(0.2));
    let sources = [source("a", &a), source("b", &b)];
    type Formula = fn(f32, f32) -> f32;
    let cases: [(BlendMode, Formula); 4] = [
        (BlendMode::Mix, |_, b| b),
        (BlendMode::Add, |a, b| a + b),
        (BlendMode::Multiply, |a, b| a * b),
        (BlendMode::Screen, |a, b| {
            1.0 - (1.0 - a) * (1.0 - b.clamp(0.0, 1.0))
        }),
    ];
    for (mode, blended) in cases {
        for factor in [0.0, 0.35, 1.0] {
            let got = c
                .evaluate(&mix_of_two(mode, factor), &sources)
                .unwrap()
                .read_linear()
                .unwrap();
            let want: Vec<f32> = a
                .chunks(4)
                .zip(b.chunks(4))
                .flat_map(|(p, q)| {
                    let mut out = [0.0; 4];
                    for k in 0..3 {
                        out[k] = p[k] + (blended(p[k], q[k]) - p[k]) * factor;
                    }
                    out[3] = p[3] + (q[3] - p[3]) * factor;
                    out
                })
                .collect();
            close(&got, &want, &format!("{mode:?} at {factor}"));
        }
    }
}

#[test]
fn a_long_diamond_is_right_although_textures_are_recycled() {
    let Some(c) = compositor() else { return };
    let a = image(0.0);
    // source -> e1 -> e2 -> e3 on one side, source -> grey on the other, both into an add,
    // then two more nodes: textures are freed and reused all along.
    let mut g = Graph::empty();
    let s = g.add(NodeKind::Source { name: "a".into() });
    let mut left = s;
    for stops in [1.0, -0.5, 0.25] {
        let e = g.add(NodeKind::Exposure { stops });
        g.connect(e, 0, left).unwrap();
        left = e;
    }
    let grey = g.add(NodeKind::Saturation { amount: 0.0 });
    g.connect(grey, 0, s).unwrap();
    let add = g.add(NodeKind::Mix {
        mode: BlendMode::Add,
        factor: 1.0,
    });
    g.connect(add, 0, left).unwrap();
    g.connect(add, 1, grey).unwrap();
    let last = g.add(NodeKind::Exposure { stops: -1.0 });
    g.connect(last, 0, add).unwrap();
    let out = g.add(NodeKind::Output);
    g.connect(out, 0, last).unwrap();
    let got = c
        .evaluate(&g, &[source("a", &a)])
        .unwrap()
        .read_linear()
        .unwrap();
    let k = 2.0f32.powf(1.0 - 0.5 + 0.25);
    let want: Vec<f32> = a
        .chunks(4)
        .flat_map(|p| {
            let l = luma(p);
            [
                (p[0] * k + l) / 2.0,
                (p[1] * k + l) / 2.0,
                (p[2] * k + l) / 2.0,
                (p[3] + p[3]) / 2.0,
            ]
        })
        .collect();
    close(&got, &want, "diamond");
    // The same source on both inputs of one node.
    let both = {
        let mut g = Graph::empty();
        let s = g.add(NodeKind::Source { name: "a".into() });
        let m = g.add(NodeKind::Mix {
            mode: BlendMode::Multiply,
            factor: 1.0,
        });
        g.connect(m, 0, s).unwrap();
        g.connect(m, 1, s).unwrap();
        let o = g.add(NodeKind::Output);
        g.connect(o, 0, m).unwrap();
        g
    };
    let got = c
        .evaluate(&both, &[source("a", &a)])
        .unwrap()
        .read_linear()
        .unwrap();
    let want: Vec<f32> = a
        .chunks(4)
        .flat_map(|p| [p[0] * p[0], p[1] * p[1], p[2] * p[2], p[3]])
        .collect();
    close(&got, &want, "same source twice");
}

#[test]
fn an_input_nothing_feeds_reads_transparent_black() {
    let Some(c) = compositor() else { return };
    let a = image(0.0);
    let mut g = Graph::empty();
    let s = g.add(NodeKind::Source { name: "a".into() });
    let m = g.add(NodeKind::Mix {
        mode: BlendMode::Add,
        factor: 1.0,
    });
    g.connect(m, 0, s).unwrap();
    let o = g.add(NodeKind::Output);
    g.connect(o, 0, m).unwrap();
    let got = c
        .evaluate(&g, &[source("a", &a)])
        .unwrap()
        .read_linear()
        .unwrap();
    // Colour + nothing = colour; alpha moves to the black's 0 at factor 1.
    let want: Vec<f32> = a.chunks(4).flat_map(|p| [p[0], p[1], p[2], 0.0]).collect();
    close(&got, &want, "unconnected");
    // An output fed by nothing has no source to take its size from.
    let mut g = Graph::empty();
    g.add(NodeKind::Source { name: "a".into() });
    g.add(NodeKind::Output);
    let result = c.evaluate(&g, &[source("a", &a)]);
    assert!(matches!(result, Err(CompositeError::NoSource)));
}

#[test]
fn a_graph_read_from_its_file_gives_the_same_image() {
    let Some(c) = compositor() else { return };
    let a = image(0.0);
    let mut graph = Graph::default();
    let order = graph.order_for(graph.output().unwrap());
    graph
        .set_kind(order[1], NodeKind::Exposure { stops: 0.75 })
        .unwrap();
    graph
        .set_kind(order[2], NodeKind::Saturation { amount: 0.4 })
        .unwrap();
    let back = Graph::from_json(&graph.to_json()).unwrap();
    let sources = [source("image", &a)];
    let first = c.evaluate(&graph, &sources).unwrap().read_linear().unwrap();
    let second = c.evaluate(&back, &sources).unwrap().read_linear().unwrap();
    assert_eq!(first, second);
    assert_ne!(first, a);
}

#[test]
fn the_display_image_is_srgb() {
    let Some(c) = compositor() else { return };
    let mut a = vec![0.0f32; (SIZE[0] * SIZE[1] * 4) as usize];
    a[..4].copy_from_slice(&[0.5, 0.0, 1.0, 0.5]);
    a[4..8].copy_from_slice(&[4.0, -1.0, 0.0031308 * 0.5, 1.0]);
    let bytes = c
        .evaluate(&chain(vec![]), &[source("a", &a)])
        .unwrap()
        .read_srgb8()
        .unwrap();
    assert_eq!(&bytes[..4], &[188, 0, 255, 128]);
    // Over-range clips, negatives clip, the linear toe of the curve is used.
    assert_eq!(&bytes[4..8], &[255, 0, 5, 255]);
}

#[test]
fn bad_evaluations_say_why() {
    let Some(c) = compositor() else { return };
    let a = image(0.0);
    let no_output = Graph::empty();
    assert!(matches!(
        c.evaluate(&no_output, &[]),
        Err(CompositeError::NoOutput)
    ));
    let mut only_output = Graph::empty();
    only_output.add(NodeKind::Output);
    assert!(matches!(
        c.evaluate(&only_output, &[]),
        Err(CompositeError::NoSource)
    ));
    assert!(matches!(
        c.evaluate(&chain(vec![]), &[]),
        Err(CompositeError::MissingSource(name)) if name == "a"
    ));
    let short = &a[..a.len() - 4];
    assert!(matches!(
        c.evaluate(&chain(vec![]), &[source("a", short)]),
        Err(CompositeError::BadImage(..))
    ));
    let empty = SourceImage {
        name: "a",
        size: [0, 5],
        rgba: &[],
    };
    assert!(matches!(
        c.evaluate(&chain(vec![]), &[empty]),
        Err(CompositeError::BadImage(..))
    ));
    let small = vec![0.5f32; 4 * 4];
    let other = SourceImage {
        name: "b",
        size: [2, 2],
        rgba: &small,
    };
    assert!(matches!(
        c.evaluate(&mix_of_two(BlendMode::Add, 1.0), &[source("a", &a), other]),
        Err(CompositeError::SizeMismatch(..))
    ));
}

#[test]
fn only_the_nodes_the_output_needs_are_run() {
    let Some(c) = compositor() else { return };
    let a = image(0.0);
    let mut g = chain(vec![]);
    // A stray source nobody supplies must not matter: nothing reads it.
    let stray = g.add(NodeKind::Source {
        name: "unused".into(),
    });
    let _: NodeId = stray;
    assert!(c.evaluate(&g, &[source("a", &a)]).is_ok());
}
