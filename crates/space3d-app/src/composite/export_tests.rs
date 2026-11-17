//! Exporting the composited picture and the passes (software Vulkan).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui::Context;
use space3d_compositor::{Compositor, Graph, SourceImage};
use space3d_io::{ImageFormat, ImageOptions, read_exr};
use space3d_ui::{CompositeExport, RenderDevice, Shell};

use super::Composite;
use super::export::{ExportJob, pass_path, run as run_export};
use super::passes_tests::{reading, render_of_a_planet, run, shell};
use crate::path_render::{PathRender, SourcePicture};
use crate::path_render_tests::device;

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("space3d-cexp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn request(path: &Path, format: ImageFormat, passes: bool) -> CompositeExport {
    CompositeExport {
        path: path.to_path_buf(),
        options: ImageOptions {
            format,
            ..ImageOptions::default()
        },
        passes,
    }
}

/// Waits for the exports in flight to be answered.
fn finish(composite: &mut Composite, shell: &mut Shell, ctx: &Context) {
    let end = Instant::now() + Duration::from_secs(60);
    while composite.exporting > 0 {
        assert!(Instant::now() < end, "the export never ended");
        std::thread::sleep(Duration::from_millis(2));
        composite.collect(shell, ctx);
    }
}

#[test]
fn passes_are_named_next_to_the_picture() {
    assert_eq!(
        pass_path(Path::new("/a/b/shot.png"), "depth"),
        Path::new("/a/b/shot.depth.exr")
    );
    assert_eq!(pass_path(Path::new("shot"), "id"), Path::new("shot.id.exr"));
}

#[test]
fn a_render_is_exported_as_float_exr_with_its_passes_exactly() {
    let Some((mut render, ctx, _)) = render_of_a_planet(RenderDevice::Gpu) else {
        return;
    };
    let (device, queue) = device().expect("a device");
    let mut composite = Composite::new(&device, &queue);
    let mut shell = shell();
    // A graph that reads the depth gets the passes drawn; then the graph goes back to the picture.
    shell.set_composite_graph(reading("depth"));
    run(&mut composite, &mut shell, &mut render, &ctx);
    shell.set_composite_graph(reading("image"));
    run(&mut composite, &mut shell, &mut render, &ctx);
    assert!(render.passes_ready());

    let d = dir("exr");
    let path = d.join("shot.exr");
    composite.export(
        request(&path, ImageFormat::Exr32, true),
        &mut shell,
        &render,
        &ctx,
    );
    assert_eq!(composite.exporting, 1);
    finish(&mut composite, &mut shell, &ctx);

    // The picture: the render's own, through a graph that changes nothing (half-float texture).
    let (size, back) = read_exr(&path).unwrap();
    let picture = render.source_picture().unwrap();
    assert_eq!(size, picture.size);
    for (got, want) in back.iter().zip(&picture.rgba) {
        assert!(
            (got - want).abs() <= 2e-3 * want.abs().max(1.0),
            "{got} vs {want}"
        );
    }
    // The passes: written by themselves, bit for bit.
    for name in ["depth", "normal", "emission", "id", "ao"] {
        let (size, back) = read_exr(&pass_path(&path, name)).unwrap();
        let want = render.source_pass(name).unwrap();
        assert_eq!(size, want.size, "{name}");
        assert!(back == want.rgba, "{name} changed on its way to the file");
    }
    // The identifier survives the file: the planet is 5, the sky nothing.
    let (_, ids) = read_exr(&pass_path(&path, "id")).unwrap();
    let id = |x: usize, y: usize| {
        let p = &ids[(y * 32 + x) * 4..];
        space3d_compositor::decode_id([p[0], p[1], p[2]])
    };
    assert_eq!((id(16, 12), id(0, 0)), (5, 0));
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 6);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_png_export_is_the_display_picture_and_adds_no_pass_unless_asked() {
    let Some((mut render, ctx, _)) = render_of_a_planet(RenderDevice::Gpu) else {
        return;
    };
    let (device, queue) = device().expect("a device");
    let mut composite = Composite::new(&device, &queue);
    let mut shell = shell();
    run(&mut composite, &mut shell, &mut render, &ctx);
    let d = dir("png");
    let path = d.join("shot.png");
    composite.export(
        request(&path, ImageFormat::Png8, false),
        &mut shell,
        &render,
        &ctx,
    );
    finish(&mut composite, &mut shell, &ctx);
    let mut reader =
        png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&path).unwrap()))
            .read_info()
            .unwrap();
    let mut bytes = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut bytes).unwrap();
    assert_eq!((info.width, info.height), (32, 24));
    // The same pixels as the preview shows (8-bit sRGB of the same evaluation).
    let compositor = Compositor::new(&device, &queue);
    let picture = render.source_picture().unwrap();
    let source = SourceImage {
        name: "image",
        size: picture.size,
        rgba: &picture.rgba,
    };
    let shown = compositor
        .evaluate(shell.composite_graph(), &[source])
        .unwrap()
        .read_srgb8()
        .unwrap();
    for (got, want) in bytes.iter().zip(&shown) {
        assert!(got.abs_diff(*want) <= 1, "{got} vs {want}");
    }
    assert_eq!(
        std::fs::read_dir(&d).unwrap().count(),
        1,
        "the picture alone"
    );
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn an_export_that_cannot_have_its_passes_says_so_and_writes_nothing() {
    let (device, queue) = device().map_or((None, None), |(d, q)| (Some(d), Some(q)));
    let (Some(device), Some(queue)) = (device, queue) else {
        return;
    };
    let ctx = Context::default();
    let d = dir("nopass");
    // No render at all.
    let mut composite = Composite::new(&device, &queue);
    let mut shell = shell();
    let render = PathRender::new(&device, &queue, true);
    composite.export(
        request(&d.join("a.exr"), ImageFormat::Exr16, false),
        &mut shell,
        &render,
        &ctx,
    );
    assert_eq!(composite.exporting, 0);
    // A render on the processor has no passes.
    let Some((mut cpu, ctx, _)) = render_of_a_planet(RenderDevice::Cpu) else {
        return;
    };
    shell.set_composite_graph(reading("normal"));
    run(&mut composite, &mut shell, &mut cpu, &ctx);
    composite.export(
        request(&d.join("b.exr"), ImageFormat::Exr16, true),
        &mut shell,
        &cpu,
        &ctx,
    );
    assert_eq!(composite.exporting, 0);
    assert!(!d.exists(), "nothing was written");
}

fn job(passes: Vec<(String, SourcePicture)>, path: &Path, format: ImageFormat) -> ExportJob {
    ExportJob {
        graph: Graph::default(),
        // A pixel pair with an HDR value: (40, 0.5, 0.25).
        sources: vec![(
            "image".into(),
            SourcePicture {
                size: [2, 1],
                rgba: [40.0, 0.5, 0.25, 1.0].repeat(2),
            },
        )],
        passes,
        path: path.to_path_buf(),
        options: ImageOptions {
            format,
            ..ImageOptions::default()
        },
    }
}

#[test]
fn the_exr_keeps_what_the_display_picture_clips_and_a_failure_removes_every_file() {
    let Some((device, queue)) = device() else {
        return;
    };
    let compositor = Compositor::new(&device, &queue);
    let d = dir("run");
    let path = d.join("hdr.exr");
    let done = run_export(&compositor, &job(Vec::new(), &path, ImageFormat::Exr16)).unwrap();
    assert_eq!((done.size, done.files), ([2, 1], 1));
    let (_, back) = read_exr(&path).unwrap();
    assert_eq!(back[0], 40.0, "above 1 stays above 1");
    // Passes of the wrong length: the picture written first is removed with them.
    let bad = SourcePicture {
        size: [2, 2],
        rgba: vec![0.0; 3],
    };
    let path = d.join("bad.exr");
    let err = run_export(
        &compositor,
        &job(vec![("depth".into(), bad)], &path, ImageFormat::Exr32),
    );
    assert!(err.is_err());
    assert!(!path.exists(), "the picture is gone");
    // A graph with no output cannot be exported.
    let mut empty = Graph::default();
    let output = empty.output().unwrap();
    empty.remove(output).unwrap();
    let mut no_output = job(Vec::new(), &d.join("none.exr"), ImageFormat::Exr16);
    no_output.graph = empty;
    assert!(run_export(&compositor, &no_output).is_err());
    assert!(!d.join("none.exr").exists());
    std::fs::remove_dir_all(d).unwrap();
}
