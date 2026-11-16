//! The path-traced render in the application. The tracer runs on its own thread
//! ([`BackgroundRender`]: scene preparation, tile-samples, read-backs), so the interface only
//! polls it: it uploads the pictures the worker publishes through an egui texture, hands the
//! worker's snapshots to a second thread that denoises them while the render goes on, and
//! forwards start / cancel. The denoising settings apply live.

use std::sync::Arc;

use egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions};
use space3d_pathtracer::{
    Backend, BackgroundRender, BackgroundState, Cadence, CpuLimit, CpuRender, Denoiser, Engine,
    Frame, PathTracer, Phase, Picture, ProgressiveDenoiser, PtCamera, PtScene, Publish,
    RenderOptions, cpu_limits, srgb8,
};
use space3d_ui::{
    AoParams, DenoiseMode, RenderCommand, RenderFilter, RenderLimit, RenderSettings, RenderStatus,
    RenderView, Shell, ViewportView,
};

use crate::path_passes::PassState;
use crate::path_scene::{self, SceneData};

/// Side of a tile in pixels: small enough for a quick cancel on a slow GPU.
const TILE: u32 = 128;

/// What the texture shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    /// The raw picture the worker published, by order of arrival.
    Raw(u64),
    /// The denoised picture of a snapshot with this many samples.
    Frame(u32),
    /// A data pass (never the image).
    Pass(RenderView),
}

/// What the preview shows besides the render itself.
#[derive(Debug, Clone, Copy, Default)]
pub struct Display {
    /// The picture or a pass.
    pub view: RenderView,
    /// Radius and strength of the occlusion pass.
    pub ao: AoParams,
}

/// Whether the denoised picture of `backend` at `samples` is shown, rather than the raw one.
fn frame_wanted(settings: &RenderSettings, backend: Backend, samples: u32) -> bool {
    settings.denoise != DenoiseMode::Off
        && match backend {
            Backend::Oidn => true,
            Backend::ATrous => settings.atrous_shown(samples),
        }
}

/// What the processor's tracer leaves out of `scene`, for the panel.
fn limits_of(scene: &PtScene) -> Vec<RenderLimit> {
    cpu_limits(scene)
        .into_iter()
        .map(|limit| match limit {
            CpuLimit::Planets => RenderLimit::Planets,
            CpuLimit::Stars => RenderLimit::Stars,
            CpuLimit::Fog => RenderLimit::Fog,
            CpuLimit::Volumes => RenderLimit::Volumes,
            CpuLimit::Nebula => RenderLimit::Nebula,
            CpuLimit::SurfaceLayers => RenderLimit::SurfaceLayers,
        })
        .collect()
}

struct Job {
    worker: BackgroundRender,
    scene: Arc<PtScene>,
    camera: PtCamera,
    /// The tracer of a GPU render: the passes need it (there are none on the processor).
    tracer: Option<Arc<PathTracer>>,
    passes: PassState,
    size: [u32; 2],
    total: u32,
    on_cpu: bool,
    limits: Vec<RenderLimit>,
    state: BackgroundState,
    mode: DenoiseMode,
    denoiser: Option<ProgressiveDenoiser>,
    frame: Option<Frame>,
    /// A snapshot was asked of the worker for the current denoiser and has not come yet.
    awaiting: bool,
    /// The newest raw picture and how many have come.
    raw: Option<Picture>,
    raws: u64,
    shown: Option<Shown>,
}

/// The path-traced render of the application: at most one at a time.
pub struct PathRender {
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// Whether the GPU can run the tracer (`GpuCapabilities::supports_gpu_path_tracing`).
    gpu_capable: bool,
    /// Compiled on the first GPU render.
    tracer: Option<Arc<PathTracer>>,
    /// OIDN if it can be loaded (loaded once, on the first render that wants it).
    auto: Option<Denoiser>,
    job: Option<Job>,
    texture: Option<TextureHandle>,
    status: RenderStatus,
}

impl PathRender {
    /// A renderer on the application's device; `gpu_capable` tells whether the GPU can run the
    /// tracer (otherwise the processor does).
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, gpu_capable: bool) -> Self {
        Self {
            device: device.clone(),
            queue: queue.clone(),
            gpu_capable,
            tracer: None,
            auto: None,
            job: None,
            texture: None,
            status: RenderStatus::default(),
        }
    }

    /// What the panels show about the render.
    pub fn status(&self) -> &RenderStatus {
        &self.status
    }

    /// The texture of the picture and its size.
    pub fn texture(&self) -> Option<(TextureId, [u32; 2])> {
        let size = self.job.as_ref()?.size;
        Some((self.texture.as_ref()?.id(), size))
    }

    /// The picture of a pass once it is drawn (tests read it; the preview shows it).
    #[cfg(test)]
    pub fn pass_picture(&self, view: RenderView) -> Option<&[u8]> {
        self.job.as_ref()?.passes.picture(view)
    }

    /// The newest raw picture the worker published (tests look at its pixels).
    #[cfg(test)]
    pub fn raw_picture(&self) -> Option<&[u8]> {
        Some(&self.job.as_ref()?.raw.as_ref()?.rgba)
    }

    /// Whether passes are being drawn.
    pub fn passes_busy(&self) -> bool {
        self.job.as_ref().is_some_and(|j| j.passes.busy())
    }

    /// The tracer, compiled on first use.
    fn gpu_tracer(&mut self) -> Arc<PathTracer> {
        let (device, queue) = (&self.device, &self.queue);
        self.tracer
            .get_or_insert_with(|| Arc::new(PathTracer::new(device, queue)))
            .clone()
    }

    /// Starts rendering `scene` (the render in progress, if any, is dropped: its worker stops
    /// after the step in flight). Nothing here waits for the scene to be prepared.
    pub fn start(&mut self, scene: &PtScene, camera: &PtCamera, settings: &RenderSettings) {
        self.job = None;
        self.status = RenderStatus::default();
        let on_cpu = settings.device.uses_cpu(self.gpu_capable);
        if !on_cpu && !self.gpu_capable {
            let message = "this graphics card cannot run the path tracer (choose the processor)";
            tracing::error!("cannot start the render: {message}");
            self.status.error = Some(message.into());
            return;
        }
        let options = RenderOptions {
            size: settings.size,
            samples: settings.samples,
            tile: TILE,
            ..RenderOptions::default()
        };
        let tracer = (!on_cpu).then(|| self.gpu_tracer());
        let scene = Arc::new(scene.clone());
        let camera = *camera;
        let prepare = {
            let (tracer, scene) = (tracer.clone(), scene.clone());
            move || match tracer {
                Some(tracer) => tracer.begin(&scene, &camera, &options).map(Engine::Gpu),
                None => CpuRender::begin(&scene, &camera, &options).map(Engine::Cpu),
            }
        };
        let worker = match BackgroundRender::spawn(prepare, Publish::default()) {
            Ok(worker) => worker,
            Err(err) => {
                tracing::error!("cannot start the render thread: {err}");
                self.status.error = Some(err.to_string());
                return;
            }
        };
        tracing::info!(
            "path-traced render on the {}: {} x {}, {} samples",
            if on_cpu { "processor" } else { "GPU" },
            options.size[0],
            options.size[1],
            options.samples
        );
        let limits = if on_cpu {
            limits_of(&scene)
        } else {
            Vec::new()
        };
        self.status.running = true;
        self.status.preparing = true;
        self.status.on_cpu = on_cpu;
        self.status.limits = limits.clone();
        self.status.total = options.samples;
        self.job = Some(Job {
            worker,
            scene,
            camera,
            tracer,
            passes: PassState::Idle,
            size: options.size,
            total: options.samples,
            on_cpu,
            limits,
            state: BackgroundState {
                phase: Phase::Preparing,
                progress: 0.0,
                samples: 0,
                triangles: 0,
            },
            mode: DenoiseMode::Off,
            denoiser: None,
            frame: None,
            awaiting: false,
            raw: None,
            raws: 0,
            shown: None,
        });
        self.set_mode(settings.denoise);
    }

    /// Stops drawing samples after the step in flight; the picture so far stays (and is
    /// denoised one last time).
    pub fn cancel(&mut self) {
        if let Some(job) = &self.job {
            job.worker.cancel();
        }
    }

    /// The denoiser `mode` asks for (`None` = show the raw samples).
    fn denoiser_for(&mut self, mode: DenoiseMode) -> Option<Denoiser> {
        match mode {
            DenoiseMode::Off => None,
            DenoiseMode::ATrous => Some(Denoiser::atrous()),
            DenoiseMode::Auto => Some(self.auto.get_or_insert_with(Denoiser::auto).clone()),
            DenoiseMode::Oidn => match Denoiser::oidn() {
                Ok(denoiser) => Some(denoiser),
                Err(err) => {
                    tracing::warn!("{err}");
                    self.status.error = Some(err.to_string());
                    None
                }
            },
        }
    }

    /// Switches the render to the denoising `mode` (a new worker; nothing is shown from the old).
    fn set_mode(&mut self, mode: DenoiseMode) {
        let denoiser = self.denoiser_for(mode).and_then(|d| {
            ProgressiveDenoiser::new(d, Cadence::default())
                .inspect_err(|e| tracing::error!("cannot start the denoising thread: {e}"))
                .ok()
        });
        if let Some(job) = &mut self.job {
            job.mode = mode;
            job.worker.set_snapshots(denoiser.is_some());
            if denoiser.is_some() {
                job.worker.snapshot_now();
            }
            job.awaiting = denoiser.is_some();
            job.denoiser = denoiser;
            job.frame = None;
            job.shown = None;
        }
    }

    /// Collects what the workers have published and refreshes the texture. Never waits. Returns
    /// whether another look is needed soon.
    pub fn tick(&mut self, ctx: &Context, settings: &RenderSettings, display: &Display) -> bool {
        let Some(mode) = self.job.as_ref().map(|j| j.mode) else {
            return false;
        };
        if mode != settings.denoise {
            self.status.error = None;
            self.set_mode(settings.denoise);
        }
        let Some(job) = self.job.as_mut() else {
            return false;
        };
        job.state = job.worker.state();
        let running = !job.state.phase.finished();
        let mut failure = match &job.state.phase {
            Phase::Failed(message) => Some(message.clone()),
            _ => None,
        };
        if let Some(raw) = job.worker.take_raw() {
            job.raw = Some(raw);
            job.raws += 1;
        }
        if let Some(denoiser) = &job.denoiser {
            if let Some(snapshot) = job.worker.take_snapshot() {
                job.awaiting = false;
                denoiser.submit(snapshot);
            }
            match denoiser.take() {
                Some(Ok(frame)) => job.frame = Some(frame),
                Some(Err(err)) => failure = Some(err.to_string()),
                None => {}
            }
        }
        let wanted = display.view != RenderView::Image;
        if let Some(tracer) = &job.tracer {
            let spawn = (tracer, &job.scene, job.camera, job.size, TILE, display.ao);
            if let Some(message) = job.passes.advance(wanted, spawn) {
                failure = Some(message);
            }
        }
        let want = match display.view {
            view if job.passes.ready() && view != RenderView::Image => Shown::Pass(view),
            _ => Self::choose(job, settings),
        };
        let pending = job.denoiser.as_ref().is_some_and(|d| d.busy()) || job.passes.busy();
        let mut upload = None;
        if job.shown != Some(want) {
            upload = Self::picture(job, want);
            job.shown = Some(want);
        }
        self.status.running = running;
        self.status.preparing = job.state.phase == Phase::Preparing;
        self.status.progress = job.state.progress;
        self.status.on_cpu = job.on_cpu;
        self.status.limits.clone_from(&job.limits);
        self.status.samples = job.state.samples;
        self.status.total = job.total;
        self.status.filter = match (want, &job.frame) {
            (Shown::Frame(_), Some(f)) => Some(match f.image.backend {
                Backend::Oidn => (
                    RenderFilter::Oidn,
                    f.image.device.as_ref().map(|d| d.name.clone()),
                ),
                Backend::ATrous => (RenderFilter::ATrous, None),
            }),
            _ => None,
        };
        let size = job.size;
        // A texture touched after the frame was built reaches egui on the next one.
        let waiting = job.awaiting && job.state.samples > 0;
        let again = running || pending || waiting || upload.is_some();
        if let Some(rgba) = upload {
            let image = ColorImage::from_rgba_unmultiplied(size.map(|s| s as usize), &rgba);
            match &mut self.texture {
                Some(texture) => texture.set(image, TextureOptions::LINEAR),
                None => {
                    self.texture =
                        Some(ctx.load_texture("path-render", image, TextureOptions::LINEAR));
                }
            }
        }
        if let Some(message) = failure {
            if self.status.error.as_ref() != Some(&message) {
                tracing::error!("render failed: {message}");
            }
            self.status.error = Some(message);
        }
        again
    }

    /// What to show now: the newest denoised picture when the settings let it, else the newest
    /// raw one (`Raw(0)` before any has come: nothing to upload).
    fn choose(job: &Job, settings: &RenderSettings) -> Shown {
        match &job.frame {
            Some(f) if frame_wanted(settings, f.image.backend, f.samples) => {
                Shown::Frame(f.samples)
            }
            _ => Shown::Raw(job.raws),
        }
    }

    /// The 8-bit picture for `shown` (`None` when there is nothing to show yet).
    fn picture(job: &Job, shown: Shown) -> Option<Vec<u8>> {
        match shown {
            Shown::Pass(view) => job.passes.picture(view).map(<[u8]>::to_vec),
            Shown::Frame(_) => job.frame.as_ref().map(|f| srgb8(&f.image.pixels)),
            Shown::Raw(_) => job.raw.as_ref().map(|p| p.rgba.clone()),
        }
    }
}

/// Connects the render panels to the renderer: starts or cancels what they asked for, draws a
/// slice of the render and tells the panels how it goes. Returns whether to draw another frame.
pub fn wire(
    shell: &mut Shell,
    render: &mut PathRender,
    view: &ViewportView,
    ctx: &Context,
) -> bool {
    match shell.take_render_command() {
        Some(RenderCommand::Start) => {
            let settings = shell.render_settings();
            let scene = path_scene::build(&SceneData {
                objects: &shell.scene_objects(),
                materials: &shell.materials(),
                lights: &shell.scene_lights(),
                volumes: &shell.scene_volumes(),
                world: &shell.world(),
                fog: &shell.fog(),
            });
            render.start(&scene, &path_scene::camera(view), &settings);
        }
        Some(RenderCommand::Cancel) => render.cancel(),
        None => {}
    }
    let display = Display {
        view: shell.render_view(),
        ao: shell.ao(),
    };
    let again = render.tick(ctx, &shell.render_settings(), &display);
    shell.set_render_status(render.status().clone());
    shell.set_render_texture(render.texture());
    again
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_filter_is_shown_only_up_to_its_limit() {
        let s = RenderSettings::default();
        assert!(frame_wanted(&s, Backend::ATrous, s.atrous_samples));
        assert!(!frame_wanted(&s, Backend::ATrous, s.atrous_samples + 1));
    }

    #[test]
    fn oidn_is_shown_at_any_count_and_off_shows_nothing_filtered() {
        let mut s = RenderSettings::default();
        assert!(frame_wanted(&s, Backend::Oidn, 10_000));
        s.denoise = DenoiseMode::Off;
        assert!(!frame_wanted(&s, Backend::Oidn, 1));
    }
}
