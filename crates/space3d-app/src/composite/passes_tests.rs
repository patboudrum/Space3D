//! The tracer's passes as sources of the compositing graph (software Vulkan).

use std::time::{Duration, Instant};

use egui::Context;
use space3d_compositor::{Graph, NodeKind};
use space3d_pathtracer::PtPlanet;
use space3d_ui::{
    DenoiseMode, GpuSummary, ImageFailure, Layouts, PassesProblem, RenderDevice, Shell, Workspace,
};

use super::Composite;
use crate::path_render::{Display, PathRender};
use crate::path_render_tests::{device, scene, settings};

pub(super) fn shell() -> Shell {
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "test".into(),
        device_type: "test".into(),
    };
    let mut shell = Shell::new(Layouts::default(), gpu);
    shell.set_active(Workspace::Composite);
    shell
}

/// The default graph with its source node reading `name`.
pub(super) fn reading(name: &str) -> Graph {
    let mut graph = Graph::default();
    let source = graph.nodes()[0].id;
    graph
        .set_kind(source, NodeKind::Source { name: name.into() })
        .unwrap();
    graph
}

/// A render of a planet in the middle of a sky, on the graphics card or the processor.
pub(super) fn render_of_a_planet(device: RenderDevice) -> Option<(PathRender, Context, Display)> {
    let (device_, queue) = device_pair()?;
    let mut render = PathRender::new(&device_, &queue, true);
    let mut s = settings(2, DenoiseMode::Off);
    s.device = device;
    let (mut scene, camera) = scene();
    scene.planets.push(PtPlanet {
        planet: space3d_core::PlanetParams::new(space3d_core::PlanetKind::Gas, 1),
        world: glam::DMat4::IDENTITY,
        id: 5,
    });
    render.start(&scene, &camera, &s);
    Some((render, Context::default(), Display::default()))
}

fn device_pair() -> Option<(wgpu::Device, wgpu::Queue)> {
    device()
}

/// Runs the render, the passes it is asked for and the compositor until nothing is awaited.
pub(super) fn run(
    composite: &mut Composite,
    shell: &mut Shell,
    render: &mut PathRender,
    ctx: &Context,
) {
    let s = settings(2, DenoiseMode::Off);
    let display = Display {
        passes: crate::path_render::passes_wanted(shell),
        ..Display::default()
    };
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        let again = render.tick(ctx, &s, &display);
        composite.wire(shell, render, ctx);
        if !again && !composite.busy() {
            return;
        }
        assert!(Instant::now() < end, "never settled");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_source_node_reads_the_depth_pass_and_the_passes_are_drawn_only_because_of_it() {
    let Some((mut render, ctx, _)) = render_of_a_planet(RenderDevice::Gpu) else {
        return;
    };
    let (device, queue) = device().expect("a device");
    let mut composite = Composite::new(&device, &queue);
    let mut shell = shell();
    // The picture alone: no pass is drawn.
    run(&mut composite, &mut shell, &mut render, &ctx);
    assert!(shell.composite_texture().is_some() && !render.passes_ready());
    // A graph that reads the depth: the passes are drawn, the picture follows.
    shell.set_composite_graph(reading("depth"));
    run(&mut composite, &mut shell, &mut render, &ctx);
    assert!(render.passes_ready());
    assert!(shell.composite_error().is_none());
    assert_eq!(shell.composite_texture().map(|t| t.1), Some([32, 24]));
    let depth = render.source_pass("depth").expect("the depth");
    let at = |x: usize, y: usize| depth.rgba[(y * 32 + x) * 4..][..4].to_vec();
    assert!(at(16, 12)[0] > 1.0, "the planet is some units away");
    assert_eq!(at(0, 0), [0.0; 4], "the sky has no depth");
    assert!(render.source_pass("image").is_none());
}

#[test]
fn passes_a_render_on_the_processor_cannot_give_are_reported() {
    let Some((mut render, ctx, _)) = render_of_a_planet(RenderDevice::Cpu) else {
        return;
    };
    let (device, queue) = device().expect("a device");
    let mut composite = Composite::new(&device, &queue);
    let mut shell = shell();
    shell.set_composite_graph(reading("normal"));
    run(&mut composite, &mut shell, &mut render, &ctx);
    assert!(render.passes_unavailable().is_some());
    assert!(matches!(
        shell.composite_error(),
        Some(ImageFailure::Passes(PassesProblem::NeedGpu))
    ));
    assert!(!shell.composite_busy(), "nothing is awaited");
}

#[test]
fn the_id_pass_of_a_real_render_gives_an_exact_mask_of_the_object() {
    let Some((mut render, ctx, _)) = render_of_a_planet(RenderDevice::Gpu) else {
        return;
    };
    let (device, queue) = device().expect("a device");
    let mut composite = Composite::new(&device, &queue);
    let mut shell = shell();
    shell.set_composite_graph(reading("id"));
    run(&mut composite, &mut shell, &mut render, &ctx);
    let ids = render.source_pass("id").expect("the identifiers");
    let pixel = |x: usize, y: usize| {
        let p = &ids.rgba[(y * 32 + x) * 4..][..4];
        space3d_compositor::decode_id([p[0], p[1], p[2]])
    };
    assert_eq!(pixel(16, 12), 5, "the planet's identifier, exactly");
    assert_eq!(pixel(0, 0), 0, "the sky is no object");

    // A graph: the id pass, the mask of object 5, out.
    let compositor = space3d_compositor::Compositor::new(&device, &queue);
    let mask_of = |kind: NodeKind| -> Vec<f32> {
        let mut graph = Graph::empty();
        let source = graph.add(NodeKind::Source { name: "id".into() });
        let mask = graph.add(kind);
        let output = graph.add(NodeKind::Output);
        graph.connect(mask, 0, source).unwrap();
        graph.connect(output, 0, mask).unwrap();
        let image = space3d_compositor::SourceImage {
            name: "id",
            size: ids.size,
            rgba: &ids.rgba,
        };
        let out = compositor.evaluate(&graph, &[image]).unwrap();
        out.read_linear().unwrap().chunks(4).map(|p| p[0]).collect()
    };
    let planet = mask_of(NodeKind::id_mask(5));
    let sky = mask_of(NodeKind::id_mask(0));
    let other = mask_of(NodeKind::id_mask(6));
    assert!(planet[12 * 32 + 16] > 0.999 && planet[0] < 0.001);
    assert!(other.iter().all(|m| *m < 0.001), "no object 6");
    // The planet and the sky share the picture between them, pixel by pixel.
    for (p, s) in planet.iter().zip(&sky) {
        assert!((p + s - 1.0).abs() < 2e-3);
    }
    let covered = planet.iter().filter(|m| **m > 0.5).count();
    assert!(covered > 20 && covered < 32 * 24 - 20, "{covered} pixels");
}
