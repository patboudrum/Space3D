//! The path-traced render in the application. The tracer runs on its own thread
//! ([`BackgroundRender`]: scene preparation, tile-samples, read-backs), so the interface only
//! polls it: it uploads the pictures the worker publishes through an egui texture, hands the
//! worker's snapshots to a second thread that denoises them while the render goes on, and
//! forwards start / cancel. The denoising settings apply live.

use std::sync::Arc;

use egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions};
use space3d_pathtracer::{
    Backend, BackgroundRender, BackgroundState, Cadence, CpuLimit, Denoiser, DevicePolicy, Frame,
    PathTracer, Phase, Picture, ProgressiveDenoiser, PtCamera, PtScene, cpu_limits, srgb8,
};
use space3d_ui::{
    AoParams, DenoiseMode, OidnDevice, RenderFilter, RenderLimit, RenderSettings, RenderStatus,
    RenderView,
};

use crate::path_build::Building;
use crate::path_passes::PassState;

mod failure;
mod launch;
mod source;
mod wire;

pub use failure::pt_failure;
pub use source::SourcePicture;
#[cfg(test)]
pub(crate) use wire::passes_wanted;
pub use wire::wire;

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
    /// Whether the compositor reads passes: they are drawn even while the picture is shown.
    pub passes: bool,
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
    oidn_device: OidnDevice,
    denoiser: Option<ProgressiveDenoiser>,
    frame: Option<Frame>,
    /// A snapshot was asked of the worker for the current denoiser and has not come yet.
    awaiting: bool,
    /// The newest raw picture and how many have come.
    raw: Option<Picture>,
    raws: u64,
    shown: Option<Shown>,
    /// The picture of the render itself (never a pass), for the compositor.
    image: Shown,
    /// Which render of the session this is.
    serial: u64,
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
    /// The scene of a render that is still being converted (no job yet).
    building: Option<Building>,
    texture: Option<TextureHandle>,
    status: RenderStatus,
    /// Renders started so far.
    renders: u64,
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
            building: None,
            texture: None,
            status: RenderStatus::default(),
            renders: 0,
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

    /// Triangles the tracer was given (instances counted whole), once the scene is prepared.
    #[cfg(test)]
    pub fn triangles(&self) -> usize {
        self.job.as_ref().map_or(0, |j| j.state.triangles)
    }

    /// The OIDN device the denoiser runs on.
    #[cfg(test)]
    pub fn oidn_device(&self) -> Option<OidnDevice> {
        Some(self.job.as_ref()?.oidn_device)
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

    /// The denoiser `mode` asks for (`None` = show the raw samples).
    fn denoiser_for(&mut self, mode: DenoiseMode, device: OidnDevice) -> Option<Denoiser> {
        let policy = match device {
            OidnDevice::Auto => DevicePolicy::Auto,
            OidnDevice::Cpu => DevicePolicy::Cpu,
            OidnDevice::Gpu => DevicePolicy::Gpu,
        };
        match mode {
            DenoiseMode::Off => None,
            DenoiseMode::ATrous => Some(Denoiser::atrous()),
            DenoiseMode::Auto => Some(
                self.auto
                    .get_or_insert_with(Denoiser::auto)
                    .clone()
                    .with_device(policy),
            ),
            DenoiseMode::Oidn => match Denoiser::oidn() {
                Ok(denoiser) => Some(denoiser.with_device(policy)),
                Err(err) => {
                    tracing::warn!("{err}");
                    self.status.error = Some(failure::denoise_failure(&err));
                    None
                }
            },
        }
    }

    /// Switches the render to the denoising `mode` on `device` (a new worker; nothing is shown
    /// from the old).
    fn set_mode(&mut self, mode: DenoiseMode, device: OidnDevice) {
        let denoiser = self.denoiser_for(mode, device).and_then(|d| {
            ProgressiveDenoiser::new(d, Cadence::default())
                .inspect_err(|e| tracing::error!("cannot start the denoising thread: {e}"))
                .ok()
        });
        if let Some(job) = &mut self.job {
            job.mode = mode;
            job.oidn_device = device;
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
        self.poll_building();
        let Some((mode, device)) = self.job.as_ref().map(|j| (j.mode, j.oidn_device)) else {
            return self.building.is_some();
        };
        if (mode, device) != (settings.denoise, settings.oidn_device) {
            self.status.error = None;
            self.set_mode(settings.denoise, settings.oidn_device);
        }
        let Some(job) = self.job.as_mut() else {
            return false;
        };
        job.state = job.worker.state();
        let running = !job.state.phase.finished();
        let mut problem = match &job.state.phase {
            Phase::Failed(error) => Some(failure::pt_failure(error)),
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
                Some(Err(err)) => problem = Some(failure::denoise_failure(&err)),
                None => {}
            }
        }
        let wanted = display.view != RenderView::Image || display.passes;
        if let Some(tracer) = &job.tracer {
            let spawn = (tracer, &job.scene, job.camera, job.size, TILE, display.ao);
            if let Some(error) = job.passes.advance(wanted, spawn) {
                problem = Some(error);
            }
        }
        let want = match display.view {
            view if job.passes.ready() && view != RenderView::Image => Shown::Pass(view),
            _ => Self::choose(job, settings),
        };
        job.image = Self::choose(job, settings);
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
        if let Some(error) = problem {
            if self.status.error.as_ref() != Some(&error) {
                tracing::error!("render failed: {error}");
            }
            self.status.error = Some(error);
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
