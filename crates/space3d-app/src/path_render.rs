//! The path-traced render in the application: starts the tracer on the scene of the viewport,
//! draws it a few tile-samples per frame (so the interface never freezes and a cancel is
//! immediate), has a worker thread denoise snapshots of it while it goes on, and shows the
//! picture through an egui texture. The denoising settings apply live.

use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions};
use space3d_pathtracer::{
    Backend, Cadence, Denoiser, Frame, PathTracer, Progress, ProgressiveDenoiser, PtCamera,
    PtScene, Render, RenderOptions, srgb8,
};
use space3d_ui::{
    AoParams, DenoiseMode, RenderCommand, RenderFilter, RenderSettings, RenderStatus, RenderView,
    Shell, ViewportView,
};

use crate::path_passes::PassState;
use crate::path_scene::{self, SceneData};

/// Time one frame spends drawing samples (one tile-sample is the granularity).
const STEP_BUDGET: Duration = Duration::from_millis(10);
/// Shortest delay between two reads of the raw picture while it is shown.
const RAW_REFRESH: Duration = Duration::from_millis(250);
/// Side of a tile in pixels: small enough for a quick cancel on a slow GPU.
const TILE: u32 = 128;

/// What the texture shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    /// The raw samples, after this many steps of the render.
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

struct Job {
    render: Render,
    scene: Arc<PtScene>,
    camera: PtCamera,
    passes: PassState,
    size: [u32; 2],
    total: u32,
    running: bool,
    steps: u64,
    mode: DenoiseMode,
    denoiser: Option<ProgressiveDenoiser>,
    frame: Option<Frame>,
    shown: Option<Shown>,
    shown_at: Instant,
}

/// The path-traced render of the application: at most one at a time.
pub struct PathRender {
    tracer: Arc<PathTracer>,
    /// OIDN if it can be loaded (loaded once, on the first render that wants it).
    auto: Option<Denoiser>,
    job: Option<Job>,
    texture: Option<TextureHandle>,
    status: RenderStatus,
}

impl PathRender {
    /// Compiles the tracer on the application's device.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        Self {
            tracer: Arc::new(PathTracer::new(device, queue)),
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

    /// Whether passes are being drawn.
    pub fn passes_busy(&self) -> bool {
        self.job.as_ref().is_some_and(|j| j.passes.busy())
    }

    /// Starts rendering `scene` (the render in progress, if any, is dropped).
    pub fn start(&mut self, scene: &PtScene, camera: &PtCamera, settings: &RenderSettings) {
        self.job = None;
        self.status = RenderStatus::default();
        let options = RenderOptions {
            size: settings.size,
            samples: settings.samples,
            tile: TILE,
            ..RenderOptions::default()
        };
        match self.tracer.begin(scene, camera, &options) {
            Ok(render) => {
                tracing::info!(
                    "path-traced render: {} x {}, {} samples, {} triangles",
                    options.size[0],
                    options.size[1],
                    options.samples,
                    render.triangle_count()
                );
                self.status.running = true;
                self.status.total = options.samples;
                self.job = Some(Job {
                    render,
                    scene: Arc::new(scene.clone()),
                    camera: *camera,
                    passes: PassState::Idle,
                    size: options.size,
                    total: options.samples,
                    running: true,
                    steps: 0,
                    mode: DenoiseMode::Off,
                    denoiser: None,
                    frame: None,
                    shown: None,
                    shown_at: Instant::now(),
                });
                self.set_mode(settings.denoise);
            }
            Err(err) => {
                tracing::error!("cannot start the render: {err}");
                self.status.error = Some(err.to_string());
            }
        }
    }

    /// Stops drawing samples; the picture so far stays (and is denoised one last time).
    pub fn cancel(&mut self) {
        if let Some(job) = &mut self.job {
            job.running = false;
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
            job.denoiser = denoiser;
            job.frame = None;
            job.shown = None;
        }
    }

    /// Advances the render by one frame's worth and refreshes the texture. Returns whether
    /// another frame is needed soon.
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
        let started = Instant::now();
        while job.running && started.elapsed() < STEP_BUDGET {
            job.steps += 1;
            if job.render.step() == Progress::Done {
                job.running = false;
            }
        }
        let mut failure = None;
        if let Some(denoiser) = &mut job.denoiser {
            if let Err(err) = denoiser.update(&job.render, !job.running) {
                failure = Some(err.to_string());
            }
            match denoiser.take() {
                Some(Ok(frame)) => job.frame = Some(frame),
                Some(Err(err)) => failure = Some(err.to_string()),
                None => {}
            }
        }
        let wanted = display.view != RenderView::Image;
        let spawn = (
            &self.tracer,
            &job.scene,
            job.camera,
            job.size,
            TILE,
            display.ao,
        );
        if let Some(message) = job.passes.advance(wanted, spawn) {
            failure = Some(message);
        }
        let want = match display.view {
            view if job.passes.ready() && view != RenderView::Image => Shown::Pass(view),
            _ => Self::choose(job, settings),
        };
        let pending = job.denoiser.as_ref().is_some_and(|d| d.busy()) || job.passes.busy();
        let due = match want {
            Shown::Raw(_) => !job.running || job.shown_at.elapsed() >= RAW_REFRESH,
            Shown::Frame(_) | Shown::Pass(_) => true,
        };
        let mut upload = None;
        if job.shown != Some(want) && (due || job.shown.is_none()) {
            upload = Self::picture(job, want);
            job.shown = Some(want);
            job.shown_at = Instant::now();
        }
        self.status.running = job.running;
        self.status.samples = job.render.samples_done();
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
        let again = job.running || pending || job.shown != Some(want) || upload.is_some();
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
            tracing::error!("denoising failed: {message}");
            self.status.error = Some(message);
        }
        again
    }

    /// What to show now: the newest denoised picture when the settings let it, else the raw one.
    fn choose(job: &Job, settings: &RenderSettings) -> Shown {
        match &job.frame {
            Some(f) if frame_wanted(settings, f.image.backend, f.samples) => {
                Shown::Frame(f.samples)
            }
            _ => Shown::Raw(job.steps),
        }
    }

    /// The 8-bit picture for `shown` (`None` when the GPU read fails: logged, the old stays).
    fn picture(job: &Job, shown: Shown) -> Option<Vec<u8>> {
        match shown {
            Shown::Pass(view) => job.passes.picture(view).map(<[u8]>::to_vec),
            Shown::Frame(_) => job.frame.as_ref().map(|f| srgb8(&f.image.pixels)),
            Shown::Raw(_) => job
                .render
                .read_srgb8()
                .inspect_err(|e| tracing::error!("cannot read the render: {e}"))
                .ok(),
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
