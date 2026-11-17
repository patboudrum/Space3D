//! The LUT node on the GPU: a `.cube` file read from disk, applied to known colours, checked
//! against a trilinear lookup computed on the processor.

mod common;

use common::compositor;
use space3d_compositor::{CompositeError, Graph, Lut3d, LutError, NodeKind, SourceImage};
use std::path::PathBuf;

const GAMMA: f32 = 2.2;
fn encode(v: f32) -> f32 {
    v.max(0.0).powf(1.0 / GAMMA)
}
fn decode(v: f32) -> f32 {
    v.max(0.0).powf(GAMMA)
}

/// A `.cube` file in a private directory, removed when dropped.
struct CubeFile(PathBuf);

impl CubeFile {
    fn new(name: &str, text: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("space3d-lut-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        Self(path)
    }
    fn path(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}

impl Drop for CubeFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// The text of a cube of `size` whose sample at `(r, g, b)` (each `0..=1`) is `f(r, g, b)`.
fn cube(size: usize, header: &str, f: impl Fn([f32; 3]) -> [f32; 3]) -> String {
    let mut text = format!("TITLE \"test\"\n{header}LUT_3D_SIZE {size}\n");
    for i in 0..size * size * size {
        let at = [i % size, (i / size) % size, i / (size * size)];
        let [r, g, b] = f(at.map(|v| v as f32 / (size - 1) as f32));
        text += &format!("{r:.7} {g:.7} {b:.7}\n");
    }
    text
}

fn lut(path: &str, strength: f32) -> NodeKind {
    NodeKind::Lut {
        path: path.to_owned(),
        strength,
    }
}

fn try_run(kinds: Vec<NodeKind>, colors: &[[f32; 3]]) -> Result<Vec<[f32; 4]>, CompositeError> {
    let c = compositor().expect("a Vulkan device (llvmpipe)");
    let pixels: Vec<f32> = colors
        .iter()
        .flat_map(|c| [c[0], c[1], c[2], 0.5])
        .collect();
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
        size: [colors.len() as u32, 1],
        rgba: &pixels,
    };
    let out = c.evaluate(&graph, &[source])?.read_linear().unwrap();
    Ok(out.chunks(4).map(|p| [p[0], p[1], p[2], p[3]]).collect())
}

fn run(kinds: Vec<NodeKind>, colors: &[[f32; 3]]) -> Vec<[f32; 4]> {
    try_run(kinds, colors).expect("the graph evaluates")
}

/// The table at `t` (per channel, clamped to `0..=1`), interpolated trilinearly.
fn reference(lut: &Lut3d, t: [f32; 3]) -> [f32; 3] {
    let n = lut.size as usize;
    let at = t.map(|v| v.clamp(0.0, 1.0) * (n - 1) as f32);
    let i = at.map(|v| (v.floor() as usize).min(n - 2));
    let f = [0, 1, 2].map(|c| at[c] - i[c] as f32);
    let mut out = [0.0; 3];
    for corner in 0..8usize {
        let d = [corner & 1, (corner >> 1) & 1, (corner >> 2) & 1];
        let weight: f32 = (0..3)
            .map(|c| if d[c] == 1 { f[c] } else { 1.0 - f[c] })
            .product();
        let sample = lut.data[(i[0] + d[0]) + (i[1] + d[1]) * n + (i[2] + d[2]) * n * n];
        for c in 0..3 {
            out[c] += weight * sample[c];
        }
    }
    out
}

fn close(a: f32, b: f32, what: &str) {
    assert!(
        (a - b).abs() <= 3e-3 * b.abs().max(0.1),
        "{what}: {a} != {b}"
    );
}

const COLORS: [[f32; 3]; 6] = [
    [0.0, 0.0, 0.0],
    [0.02, 0.3, 0.9],
    [0.5, 0.5, 0.5],
    [0.8, 0.1, 0.3],
    [0.18, 0.7, 0.05],
    [1.0, 1.0, 1.0],
];

#[test]
fn an_identity_table_changes_nothing_not_even_a_bright_value_or_the_alpha() {
    let file = CubeFile::new("identity.cube", &cube(17, "", |c| c));
    let mut colors = COLORS.to_vec();
    colors.push([3.0, 0.5, 40.0]);
    let out = run(vec![lut(&file.path(), 1.0)], &colors);
    for (pixel, color) in out.iter().zip(&colors) {
        for c in 0..3 {
            close(pixel[c], color[c], &format!("{color:?} channel {c}"));
        }
        assert_eq!(pixel[3], 0.5, "alpha is kept");
    }
}

#[test]
fn a_nonlinear_table_matches_the_trilinear_lookup_on_the_processor() {
    // Different on every channel and not linear, so that a swapped axis or a missing
    // interpolation cannot pass.
    let f = |c: [f32; 3]| [c[0] * c[0], 0.3 + 0.5 * c[1] * c[2], 1.0 - c[0] * 0.8];
    let text = cube(5, "", f);
    let file = CubeFile::new("curved.cube", &text);
    let table = Lut3d::parse(&text).unwrap();
    let out = run(vec![lut(&file.path(), 1.0)], &COLORS);
    for (pixel, color) in out.iter().zip(COLORS) {
        let expected = reference(&table, color.map(encode)).map(decode);
        for c in 0..3 {
            close(pixel[c], expected[c], &format!("{color:?} channel {c}"));
        }
    }
}

#[test]
fn red_runs_fastest_in_the_file() {
    // Output = (green, blue, red): only a table read in the right order gives that.
    let file = CubeFile::new("rotate.cube", &cube(9, "", |c| [c[1], c[2], c[0]]));
    let out = run(vec![lut(&file.path(), 1.0)], &[[0.9, 0.2, 0.5]]);
    close(out[0][0], 0.2, "red takes green");
    close(out[0][1], 0.5, "green takes blue");
    close(out[0][2], 0.9, "blue takes red");
}

#[test]
fn the_strength_blends_with_the_original_in_display_values() {
    let file = CubeFile::new("invert.cube", &cube(5, "", |c| c.map(|v| 1.0 - v)));
    let color = [0.5, 0.2, 0.8];
    let node = |s| run(vec![lut(&file.path(), s)], &[color])[0];
    let [none, full, half] = [0.0, 1.0, 0.5].map(node);
    for (c, original) in color.into_iter().enumerate() {
        close(none[c], original, "strength 0 is the original");
        close(
            full[c],
            decode(1.0 - encode(original)),
            "strength 1 is the table",
        );
        close(
            half[c],
            decode(0.5 * encode(original) + 0.5 * (1.0 - encode(original))),
            "halfway",
        );
    }
}

#[test]
fn the_domain_stretches_the_table_over_its_range() {
    // Domain 0..2: a display value of 1 sits in the middle of the table.
    let text = cube(3, "DOMAIN_MIN 0 0 0\nDOMAIN_MAX 2 2 2\n", |c| {
        c.map(|v| v * 0.5)
    });
    let file = CubeFile::new("domain.cube", &text);
    let out = run(vec![lut(&file.path(), 1.0)], &[[decode(1.0); 3]]);
    // Middle of the table = 0.25.
    for value in &out[0][..3] {
        close(*value, decode(0.25), "domain");
    }
}

#[test]
fn light_above_the_domain_keeps_rising_so_hdr_survives() {
    let file = CubeFile::new("flip.cube", &cube(3, "", |c| c.map(|v| 1.0 - v)));
    let bright = decode(2.0); // display value 2
    let out = run(vec![lut(&file.path(), 1.0)], &[[bright; 3]]);
    // Table at the top (1 - 1 = 0) plus the excess 2 - 1.
    for value in &out[0][..3] {
        close(*value, decode(1.0), "excess kept");
    }
}

#[test]
fn a_node_without_a_file_passes_the_image_and_later_nodes_still_run() {
    let out = run(
        vec![lut("", 1.0), NodeKind::Exposure { stops: 1.0 }],
        &COLORS,
    );
    for (pixel, color) in out.iter().zip(COLORS) {
        for c in 0..3 {
            close(pixel[c], 2.0 * color[c], "unchanged, then doubled");
        }
    }
}

#[test]
fn a_missing_or_broken_file_is_an_error_that_names_it() {
    let err = try_run(vec![lut("/nonexistent/none.cube", 1.0)], &COLORS).unwrap_err();
    assert!(matches!(
        err,
        CompositeError::Lut {
            reason: LutError::Read(_),
            ..
        }
    ));
    assert!(err.to_string().contains("none.cube"));
    let file = CubeFile::new("broken.cube", "LUT_3D_SIZE 2\n0 0 0\n");
    let err = try_run(vec![lut(&file.path(), 1.0)], &COLORS).unwrap_err();
    assert!(matches!(
        err,
        CompositeError::Lut {
            reason: LutError::Count {
                expected: 8,
                found: 1
            },
            ..
        }
    ));
}

#[test]
fn the_file_is_read_again_at_every_evaluation() {
    let file = CubeFile::new("reread.cube", &cube(3, "", |c| c));
    let node = || vec![lut(&file.path(), 1.0)];
    close(run(node(), &[[0.5; 3]])[0][0], 0.5, "identity");
    std::fs::write(&file.0, cube(3, "", |_| [0.0; 3])).unwrap();
    close(run(node(), &[[0.5; 3]])[0][0], 0.0, "now black");
}
