//! High-resolution image export in the application: starts the renderer's tiled export, advances
//! it by one drawn sample per frame (so the interface stays alive and can cancel), writes the PNG
//! row by row as the tiles come, and reports how it went.

use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use anyhow::Context;
use space3d_render::{
    Camera, DrawObject, Export, ExportOptions, ExportStatus, InstanceBatch, ViewportRenderer,
};
use space3d_ui::ImageRequest;

type Writer = png::StreamWriter<'static, BufWriter<File>>;

/// What the exporter tells the application after a step.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Share done, `0..1`.
    Progress(f32),
    /// The file is complete.
    Done { path: PathBuf, size: [u32; 2] },
    /// The export stopped; nothing is left on disk.
    Failed(String),
}

struct Active {
    job: Export<Writer>,
    path: PathBuf,
    size: [u32; 2],
}

/// The image export of the application: at most one at a time.
#[derive(Default)]
pub struct ImageExporter {
    pending: Option<ImageRequest>,
    active: Option<Active>,
}

impl ImageExporter {
    /// Asks for an export; it starts on the next frame of the 3D view, with the scene of that
    /// frame.
    pub fn request(&mut self, request: ImageRequest) {
        self.pending = Some(request);
    }

    /// `true` if an export is waiting to start or running.
    pub fn busy(&self) -> bool {
        self.pending.is_some() || self.active.is_some()
    }

    /// `true` while tiles are being drawn: the meshes of the scene must stay uploaded.
    pub fn running(&self) -> bool {
        self.active.is_some()
    }

    /// Takes the request that is waiting, if any.
    pub fn take_pending(&mut self) -> Option<ImageRequest> {
        self.pending.take()
    }

    /// Stops the export and deletes the partial file.
    pub fn cancel(&mut self) {
        self.pending = None;
        if let Some(active) = self.active.take() {
            drop(active.job);
            let _ = std::fs::remove_file(&active.path);
        }
    }

    /// Starts `request` with `scene` (the camera, objects and batches of this frame).
    pub fn start(
        &mut self,
        renderer: &mut ViewportRenderer,
        request: ImageRequest,
        scene: (Camera, Vec<DrawObject>, Vec<InstanceBatch>),
    ) -> Option<Event> {
        match begin(renderer, &request, scene) {
            Ok(job) => {
                self.active = Some(Active {
                    job,
                    path: request.path,
                    size: request.size,
                });
                Some(Event::Progress(0.0))
            }
            Err(err) => {
                let _ = std::fs::remove_file(&request.path);
                Some(Event::Failed(format!("{err:#}")))
            }
        }
    }

    /// Draws one more sample of the running export, if any.
    pub fn step(&mut self, renderer: &mut ViewportRenderer) -> Option<Event> {
        let active = self.active.as_mut()?;
        match renderer.step_export(&mut active.job) {
            Ok(ExportStatus::Running(share)) => Some(Event::Progress(share)),
            Ok(ExportStatus::Done) => {
                let Active { job, path, size } = self.active.take()?;
                match job.finish().finish().context("cannot finish the PNG") {
                    Ok(()) => Some(Event::Done { path, size }),
                    Err(err) => {
                        let _ = std::fs::remove_file(&path);
                        Some(Event::Failed(format!("{err:#}")))
                    }
                }
            }
            Err(err) => {
                let Active { path, .. } = self.active.take()?;
                let _ = std::fs::remove_file(&path);
                Some(Event::Failed(err.to_string()))
            }
        }
    }
}

fn begin(
    renderer: &mut ViewportRenderer,
    request: &ImageRequest,
    scene: (Camera, Vec<DrawObject>, Vec<InstanceBatch>),
) -> anyhow::Result<Export<Writer>> {
    let [width, height] = request.size;
    let file = create(&request.path)?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Balanced);
    let writer = encoder
        .write_header()
        .context("cannot start the PNG")?
        .into_stream_writer()
        .context("cannot start the PNG")?;
    Ok(renderer.begin_export(&ExportOptions::new(request.size), scene, writer)?)
}

fn create(path: &Path) -> anyhow::Result<File> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    File::create(path).with_context(|| format!("cannot create {}", path.display()))
}

/// Dev helper: `SPACE3D_EXPORT_IMAGE=out.png@3840x2160` exports the open project once the first
/// frames are drawn, then the application exits.
pub fn from_env() -> Option<ImageRequest> {
    let value = std::env::var("SPACE3D_EXPORT_IMAGE").ok()?;
    let (path, size) = value.rsplit_once('@')?;
    let (w, h) = size.split_once('x')?;
    Some(ImageRequest {
        path: PathBuf::from(path),
        size: [w.parse().ok()?, h.parse().ok()?],
    })
}

/// The `SPACE3D_EXPORT_IMAGE` request, waiting for the first frames to be drawn.
#[derive(Default)]
pub struct DevExport {
    request: Option<ImageRequest>,
    started: bool,
}

impl DevExport {
    /// Reads the environment.
    pub fn from_env() -> Self {
        Self {
            request: from_env(),
            started: false,
        }
    }
}

/// Frames to wait before the dev export starts, so the project and the layout are settled.
const DEV_WARMUP_FRAMES: u64 = 15;

/// Connects the shell's export requests to the renderer and reports back. Returns `true` when the
/// dev export is over and the application should exit.
pub fn wire(
    shell: &mut space3d_ui::Shell,
    viewport: &mut crate::viewport::ViewportBridge,
    dev: &mut DevExport,
    frames: u64,
) -> bool {
    if frames >= DEV_WARMUP_FRAMES
        && let Some(request) = dev.request.take()
    {
        dev.started = true;
        tracing::info!("dev image export: {}", request.path.display());
        viewport.request_export(request);
        shell.set_image_progress(Some(0.0));
    }
    if let Some(request) = shell.take_image_request() {
        viewport.request_export(request);
        shell.set_image_progress(Some(0.0));
    }
    if shell.take_image_cancel() {
        viewport.cancel_export();
        shell.image_cancelled();
    }
    match viewport.take_export_event() {
        Some(Event::Progress(share)) => shell.set_image_progress(Some(share)),
        Some(Event::Done { path, size }) => {
            tracing::info!("image exported to {}", path.display());
            shell.image_exported(&path, size);
        }
        Some(Event::Failed(message)) => shell.image_failed(&message),
        None => {}
    }
    dev.started && !viewport.exporting()
}
