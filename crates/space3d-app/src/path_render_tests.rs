//! The path-traced render of the application, headless (software Vulkan): progress, the
//! denoising switch and its limit applied live, cancelling and failing.

use std::time::{Duration, Instant};

use space3d_pathtracer::{PtCamera, PtPlanet, PtScene};
use space3d_ui::{
    DenoiseMode, RenderDevice, RenderFilter, RenderLimit, RenderSettings, RenderView,
};

use crate::path_passes::id_color;
use crate::path_render::{Display, PathRender};

fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = wgpu::Backends::PRIMARY;
    let instance = wgpu::Instance::new(descriptor);
    let options = wgpu::RequestAdapterOptions {
        force_fallback_adapter: true,
        ..Default::default()
    };
    let adapter = pollster::block_on(instance.request_adapter(&options)).ok()?;
    let gpu =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()?;
    // The instance must outlive the device in the test binary.
    std::mem::forget(instance);
    Some(gpu)
}

fn settings(samples: u32, denoise: DenoiseMode) -> RenderSettings {
    RenderSettings {
        size: [32, 24],
        samples,
        device: RenderDevice::Gpu,
        denoise,
        atrous_samples: 1000,
    }
}

fn scene() -> (PtScene, PtCamera) {
    let scene = PtScene {
        sky: [0.3, 0.4, 0.6],
        ..PtScene::default()
    };
    let camera = PtCamera::look_at(
        glam::DVec3::new(0.0, 1.0, 5.0),
        glam::DVec3::ZERO,
        glam::DVec3::Y,
        0.8,
    );
    (scene, camera)
}

/// Ticks until the render needs nothing more (or the time is up).
fn settle(render: &mut PathRender, ctx: &egui::Context, settings: &RenderSettings) {
    settle_with(render, ctx, settings, &Display::default());
}

fn settle_with(
    render: &mut PathRender,
    ctx: &egui::Context,
    settings: &RenderSettings,
    display: &Display,
) {
    let end = Instant::now() + Duration::from_secs(60);
    while render.tick(ctx, settings, display) {
        assert!(Instant::now() < end, "the render never settled");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn started(samples: u32, mode: DenoiseMode) -> Option<(PathRender, egui::Context, RenderSettings)> {
    let gpu = device()?;
    let mut render = PathRender::new(&gpu.0, &gpu.1, true);
    let s = settings(samples, mode);
    let (scene, camera) = scene();
    render.start(&scene, &camera, &s);
    Some((render, egui::Context::default(), s))
}

#[test]
fn a_render_runs_to_its_sample_count_and_shows_a_picture() {
    let Some((mut render, ctx, s)) = started(4, DenoiseMode::Off) else {
        return;
    };
    assert!(render.status().running);
    settle(&mut render, &ctx, &s);
    let status = render.status();
    assert!(!status.running && status.error.is_none(), "{status:?}");
    assert_eq!((status.samples, status.total), (4, 4));
    assert_eq!(status.filter, None, "denoising is off");
    assert_eq!(render.texture().map(|t| t.1), Some([32, 24]));
}

#[test]
fn the_filter_shows_up_to_its_limit_and_the_limit_applies_live() {
    let Some((mut render, ctx, mut s)) = started(4, DenoiseMode::ATrous) else {
        return;
    };
    settle(&mut render, &ctx, &s);
    assert_eq!(
        render.status().filter.as_ref().map(|f| f.0),
        Some(RenderFilter::ATrous)
    );
    // Lowering the limit under the sample count falls back to the raw picture...
    s.atrous_samples = 1;
    settle(&mut render, &ctx, &s);
    assert_eq!(render.status().filter, None);
    // ...and raising it brings the filtered one back.
    s.atrous_samples = 4;
    settle(&mut render, &ctx, &s);
    assert!(render.status().filter.is_some());
}

#[test]
fn switching_the_denoising_off_and_on_after_the_render_is_applied() {
    let Some((mut render, ctx, mut s)) = started(2, DenoiseMode::Off) else {
        return;
    };
    settle(&mut render, &ctx, &s);
    assert_eq!(render.status().filter, None);
    s.denoise = DenoiseMode::ATrous;
    settle(&mut render, &ctx, &s);
    assert!(render.status().filter.is_some(), "{:?}", render.status());
    s.denoise = DenoiseMode::Off;
    settle(&mut render, &ctx, &s);
    assert_eq!(render.status().filter, None);
}

#[test]
fn cancelling_keeps_the_samples_drawn_so_far() {
    let Some((mut render, ctx, s)) = started(100_000, DenoiseMode::Off) else {
        return;
    };
    let end = Instant::now() + Duration::from_secs(60);
    while render.status().samples < 2 {
        render.tick(&ctx, &s, &Display::default());
        assert!(Instant::now() < end, "no sample drawn");
    }
    render.cancel();
    settle(&mut render, &ctx, &s);
    let status = render.status();
    assert!(!status.running);
    assert!(status.samples >= 2 && status.samples < 100_000);
    assert!(render.texture().is_some());
}

#[test]
fn an_image_the_gpu_cannot_hold_is_reported_not_started() {
    let Some(gpu) = device() else { return };
    let mut render = PathRender::new(&gpu.0, &gpu.1, true);
    let mut s = settings(4, DenoiseMode::Off);
    s.size = [0, 0];
    let (scene, camera) = scene();
    render.start(&scene, &camera, &s);
    // The worker finds out and says so on a later poll.
    settle(&mut render, &egui::Context::default(), &s);
    assert!(render.status().error.is_some() && !render.status().running);
    assert!(render.texture().is_none());
}

#[test]
fn a_pass_view_draws_the_passes_of_the_render_without_blocking() {
    let Some(gpu) = device() else { return };
    let mut render = PathRender::new(&gpu.0, &gpu.1, true);
    let s = settings(2, DenoiseMode::Off);
    let (mut scene, camera) = scene();
    scene.planets.push(PtPlanet {
        planet: space3d_core::PlanetParams::new(space3d_core::PlanetKind::Gas, 1),
        world: glam::DMat4::IDENTITY,
        id: 5,
    });
    render.start(&scene, &camera, &s);
    let ctx = egui::Context::default();
    let mut display = Display::default();
    settle(&mut render, &ctx, &s);
    assert!(
        render.pass_picture(RenderView::Id).is_none(),
        "nothing drawn unasked"
    );
    for view in [RenderView::Depth, RenderView::Id, RenderView::Ao] {
        display.view = view;
        let end = Instant::now() + Duration::from_secs(60);
        while render.tick(&ctx, &s, &display) {
            assert!(Instant::now() < end, "the passes never came");
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(render.status().error.is_none(), "{:?}", render.status());
        let picture = render.pass_picture(view).expect("the pass is drawn");
        assert_eq!(picture.len(), 32 * 24 * 4);
        if view == RenderView::Id {
            let centre = (12 * 32 + 16) * 4;
            let colour = id_color(5);
            assert_eq!(
                &picture[centre..centre + 3],
                &colour,
                "the planet's node colour"
            );
            assert_eq!(&picture[0..3], &[0, 0, 0], "the sky is nothing");
        }
    }
    // Back to the image: the passes stay for the next switch.
    display.view = RenderView::Image;
    settle_with(&mut render, &ctx, &s, &display);
    assert!(render.pass_picture(RenderView::Depth).is_some());
}

fn cpu_settings(samples: u32, denoise: DenoiseMode) -> RenderSettings {
    RenderSettings {
        device: RenderDevice::Cpu,
        ..settings(samples, denoise)
    }
}

#[test]
fn the_processor_renders_in_the_background_and_lists_what_it_leaves_out() {
    let Some(gpu) = device() else { return };
    let mut render = PathRender::new(&gpu.0, &gpu.1, true);
    let s = cpu_settings(4, DenoiseMode::ATrous);
    let (mut scene, camera) = scene();
    scene.planets.push(PtPlanet {
        planet: space3d_core::PlanetParams::new(space3d_core::PlanetKind::Gas, 1),
        world: glam::DMat4::IDENTITY,
        id: 5,
    });
    scene.fog.enabled = true;
    let started = Instant::now();
    render.start(&scene, &camera, &s);
    assert!(
        started.elapsed() < Duration::from_millis(250),
        "start waited for the scene"
    );
    let status = render.status();
    assert!(status.running && status.preparing && status.on_cpu);
    assert_eq!(status.limits, [RenderLimit::Planets, RenderLimit::Fog]);
    // The interface thread is never kept: every poll is quick.
    let ctx = egui::Context::default();
    let end = Instant::now() + Duration::from_secs(60);
    let mut slowest = Duration::ZERO;
    loop {
        let t = Instant::now();
        let again = render.tick(&ctx, &s, &Display::default());
        slowest = slowest.max(t.elapsed());
        if !again {
            break;
        }
        assert!(Instant::now() < end, "the render never settled");
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        slowest < Duration::from_millis(100),
        "a tick took {slowest:?}"
    );
    let status = render.status();
    assert!(!status.running && status.error.is_none(), "{status:?}");
    assert_eq!((status.samples, status.progress), (4, 1.0));
    assert!(status.filter.is_some(), "denoised on the processor too");
    assert!(render.texture().is_some());
    let picture = render.raw_picture().expect("a picture");
    assert!(picture.chunks(4).any(|p| p[2] > 100), "the sky is drawn");
}

#[test]
fn auto_falls_back_to_the_processor_and_a_forced_gpu_is_refused_when_it_cannot() {
    let Some(gpu) = device() else { return };
    let mut render = PathRender::new(&gpu.0, &gpu.1, false);
    let (scene, camera) = scene();
    let mut s = settings(2, DenoiseMode::Off);
    s.device = RenderDevice::Auto;
    render.start(&scene, &camera, &s);
    assert!(render.status().on_cpu && render.status().error.is_none());
    s.device = RenderDevice::Gpu;
    render.start(&scene, &camera, &s);
    assert!(render.status().error.is_some() && !render.status().running);
    assert!(render.texture().is_none());
}

#[test]
fn cancelling_a_render_on_the_processor_keeps_its_picture() {
    let Some(gpu) = device() else { return };
    let mut render = PathRender::new(&gpu.0, &gpu.1, true);
    let s = cpu_settings(100_000, DenoiseMode::Off);
    let (scene, camera) = scene();
    render.start(&scene, &camera, &s);
    let ctx = egui::Context::default();
    let end = Instant::now() + Duration::from_secs(60);
    while render.status().samples < 2 {
        render.tick(&ctx, &s, &Display::default());
        assert!(Instant::now() < end, "no sample drawn");
        std::thread::sleep(Duration::from_millis(2));
    }
    render.cancel();
    settle(&mut render, &ctx, &s);
    let status = render.status();
    assert!(!status.running && status.progress < 1.0);
    assert!(status.samples >= 2 && render.texture().is_some());
}
