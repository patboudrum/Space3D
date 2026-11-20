//! Starting, cancelling and saving a render (the methods of [`PathRender`] that act on the
//! render as a whole rather than on each frame).

use std::sync::Arc;

use space3d_pathtracer::{
    BackgroundRender, BackgroundState, CpuRender, Engine, Phase, PtCamera, PtScene, Publish,
    RenderOptions,
};
use space3d_ui::{DenoiseMode, ImageFailure, RenderFailure, RenderSettings, RenderStatus};

use super::{Job, PathRender, Shown, TILE, limits_of};
use crate::path_build::{Building, Built};
use crate::path_passes::PassState;
use crate::path_scene::SceneData;

impl PathRender {
    /// Starts rendering `scene` (the render in progress, if any, is dropped: its worker stops
    /// after the step in flight). Nothing here waits for the scene to be prepared.
    pub fn start(&mut self, scene: &PtScene, camera: &PtCamera, settings: &RenderSettings) {
        self.job = None;
        self.status = RenderStatus::default();
        let on_cpu = settings.device.uses_cpu(self.gpu_capable);
        if !on_cpu && !self.gpu_capable {
            let error = RenderFailure::NeedGpu;
            tracing::error!("cannot start the render: {error}");
            self.status.error = Some(error);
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
                let error = RenderFailure::WorkerStart(err.to_string());
                tracing::error!("{error}");
                self.status.error = Some(error);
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
        self.renders += 1;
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
            oidn_device: settings.oidn_device,
            denoiser: None,
            frame: None,
            awaiting: false,
            raw: None,
            raws: 0,
            shown: None,
            image: Shown::Raw(0),
            serial: self.renders,
        });
        self.set_mode(settings.denoise, settings.oidn_device);
    }

    /// Starts a render of `data`: the scene is converted on a worker (cities and asteroid
    /// fields are generated there), then the render starts as [`Self::start`] does. The render
    /// in progress, if any, is dropped.
    pub fn start_scene(&mut self, data: SceneData, camera: PtCamera, settings: &RenderSettings) {
        self.job = None;
        self.building = None;
        self.status = RenderStatus::default();
        match Building::spawn(data, camera, *settings) {
            Ok(building) => {
                self.building = Some(building);
                self.status.running = true;
                self.status.preparing = true;
                self.status.total = settings.samples;
            }
            Err(err) => {
                let error = RenderFailure::BuilderStart(err.to_string());
                tracing::error!("{error}");
                self.status.error = Some(error);
            }
        }
    }

    /// Starts the render whose scene has just been built.
    pub(super) fn poll_building(&mut self) {
        let Some(building) = &self.building else {
            return;
        };
        match building.poll() {
            Built::Pending => {}
            Built::Ready(scene) => {
                let Some(Building {
                    camera, settings, ..
                }) = self.building.take()
                else {
                    return;
                };
                self.start(&scene, &camera, &settings);
            }
            Built::Failed => {
                self.building = None;
                tracing::error!("the scene builder stopped without a scene");
                self.status = RenderStatus {
                    error: Some(RenderFailure::BuilderStopped),
                    ..RenderStatus::default()
                };
            }
        }
    }

    /// Writes the picture on show to `path` as a PNG; returns its size.
    pub fn save(&self, path: &std::path::Path) -> Result<[u32; 2], ImageFailure> {
        let job = self.job.as_ref();
        let rgba = job
            .and_then(|j| Self::picture(j, j.shown?))
            .filter(|rgba| !rgba.is_empty());
        let (Some(job), Some(rgba)) = (job, rgba) else {
            return Err(ImageFailure::NoPicture);
        };
        crate::path_save::write_png(path, job.size, &rgba)?;
        Ok(job.size)
    }

    /// Stops drawing samples after the step in flight; the picture so far stays (and is
    /// denoised one last time).
    pub fn cancel(&mut self) {
        if self.building.take().is_some() {
            self.status.running = false;
            self.status.preparing = false;
        }
        if let Some(job) = &self.job {
            job.worker.cancel();
        }
    }
}
