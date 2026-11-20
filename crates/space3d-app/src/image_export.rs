//! High-resolution image export in the application: starts the renderer's tiled export, advances
//! it by one drawn sample per frame (so the interface stays alive and can cancel), writes the PNG
//! row by row as the tiles come, and reports how it went.

use std::collections::VecDeque;
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use space3d_render::{
    Camera, DrawObject, Export, ExportOptions, ExportStatus, InstanceBatch, Pass, ViewportRenderer,
};
use space3d_ui::{ImageFailure, ImagePass, ImageRequest};

use crate::image_errors::{create_failure, png_failure, tile_failure};

type Writer = png::StreamWriter<'static, BufWriter<File>>;
type Scene = (Camera, Vec<DrawObject>, Vec<InstanceBatch>);

/// What the exporter tells the application after a step.
#[derive(Debug)]
pub enum Event {
    /// Share done, `0..1`.
    Progress(f32),
    /// Every file is complete (`path` is the first of them).
    Done { path: PathBuf, size: [u32; 2] },
    /// The export stopped; nothing is left on disk.
    Failed(ImageFailure),
}

/// The export of a request: its passes one after the other, each into its own file.
struct Active {
    job: Export<Writer>,
    size: [u32; 2],
    /// The scene of the frame the export started on, drawn again for every pass.
    scene: Scene,
    /// The passes still to draw after the current one.
    rest: VecDeque<(Pass, PathBuf)>,
    /// Files created so far, the current one last.
    files: Vec<PathBuf>,
    total: usize,
}

impl Active {
    fn delete_files(&self) {
        self.files.iter().for_each(|f| {
            let _ = std::fs::remove_file(f);
        });
    }
}

/// The image export of the application: at most one at a time.
#[derive(Default)]
pub struct ImageExporter {
    pending: Option<ImageRequest>,
    active: Option<Active>,
}

/// The renderer's pass for the one the dialog names.
fn render_pass(pass: ImagePass) -> Pass {
    match pass {
        ImagePass::Beauty => Pass::Beauty,
        ImagePass::Depth => Pass::Depth,
        ImagePass::Normal => Pass::Normal,
        ImagePass::Emission => Pass::Emission,
        ImagePass::Id => Pass::Id,
        ImagePass::Ao => Pass::Ao,
    }
}

/// Where a pass goes: the picture at `path`, the others next to it (`name.depth.png`).
fn pass_path(path: &Path, pass: Pass) -> PathBuf {
    if pass == Pass::Beauty {
        return path.to_path_buf();
    }
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let ext = path.extension().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!("{stem}.{}.{ext}", pass.name()))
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

    /// Stops the export and deletes the partial files.
    pub fn cancel(&mut self) {
        self.pending = None;
        if let Some(active) = self.active.take() {
            active.delete_files();
        }
    }

    /// Starts `request` with `scene` (the camera, objects and batches of this frame).
    pub fn start(
        &mut self,
        renderer: &mut ViewportRenderer,
        request: ImageRequest,
        scene: Scene,
    ) -> Option<Event> {
        let mut rest: VecDeque<(Pass, PathBuf)> = request
            .passes
            .iter()
            .map(|&p| render_pass(p))
            .map(|p| (p, pass_path(&request.path, p)))
            .collect();
        let total = rest.len();
        let (pass, path) = rest.pop_front()?;
        match begin(renderer, request.size, pass, &path, scene.clone()) {
            Ok(job) => {
                self.active = Some(Active {
                    job,
                    size: request.size,
                    scene,
                    rest,
                    files: vec![path],
                    total,
                });
                Some(Event::Progress(0.0))
            }
            Err(err) => {
                let _ = std::fs::remove_file(&path);
                Some(Event::Failed(err))
            }
        }
    }

    /// Draws one more sample of the running export, if any.
    pub fn step(&mut self, renderer: &mut ViewportRenderer) -> Option<Event> {
        let active = self.active.as_mut()?;
        match renderer.step_export(&mut active.job) {
            Ok(ExportStatus::Running(share)) => {
                let done = (active.total - active.rest.len() - 1) as f32;
                Some(Event::Progress((done + share) / active.total as f32))
            }
            Ok(ExportStatus::Done) => self.next_pass(renderer),
            Err(err) => self.fail(tile_failure(err)),
        }
    }

    /// The current file is complete: starts the next pass, or ends the export.
    fn next_pass(&mut self, renderer: &mut ViewportRenderer) -> Option<Event> {
        let Active {
            job,
            size,
            scene,
            mut rest,
            mut files,
            total,
        } = self.active.take()?;
        let delete = |files: &[PathBuf]| {
            files.iter().for_each(|f| {
                let _ = std::fs::remove_file(f);
            });
        };
        let current = files.last().cloned().unwrap_or_default();
        if let Err(err) = job.finish().finish() {
            delete(&files);
            return Some(Event::Failed(png_failure(&current, err)));
        }
        let Some((pass, path)) = rest.pop_front() else {
            return Some(Event::Done {
                path: files[0].clone(),
                size,
            });
        };
        files.push(path.clone());
        match begin(renderer, size, pass, &path, scene.clone()) {
            Ok(job) => {
                let share = (total - rest.len() - 1) as f32 / total as f32;
                self.active = Some(Active {
                    job,
                    size,
                    scene,
                    rest,
                    files,
                    total,
                });
                Some(Event::Progress(share))
            }
            Err(err) => {
                delete(&files);
                Some(Event::Failed(err))
            }
        }
    }

    /// The export failed: nothing is kept.
    fn fail(&mut self, failure: ImageFailure) -> Option<Event> {
        self.active.take()?.delete_files();
        Some(Event::Failed(failure))
    }
}

fn begin(
    renderer: &mut ViewportRenderer,
    size: [u32; 2],
    pass: Pass,
    path: &Path,
    scene: Scene,
) -> Result<Export<Writer>, ImageFailure> {
    let [width, height] = size;
    let file = create(path)?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
    if pass == Pass::Depth {
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::Sixteen);
    } else {
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
    }
    encoder.set_compression(png::Compression::Balanced);
    let writer = encoder
        .write_header()
        .and_then(png::Writer::into_stream_writer)
        .map_err(|e| png_failure(path, e))?;
    let options = ExportOptions {
        pass,
        ..ExportOptions::new(size)
    };
    renderer
        .begin_export(&options, scene, writer)
        .map_err(tile_failure)
}

fn create(path: &Path) -> Result<File, ImageFailure> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| create_failure(dir, e))?;
    }
    File::create(path).map_err(|e| create_failure(path, e))
}

/// Dev helper: `SPACE3D_EXPORT_IMAGE=out.png@3840x2160` exports the open project once the first
/// frames are drawn, then the application exits.
pub fn from_env() -> Option<ImageRequest> {
    let value = std::env::var("SPACE3D_EXPORT_IMAGE").ok()?;
    let (path, size) = value.rsplit_once('@')?;
    let (w, h) = size.split_once('x')?;
    // `SPACE3D_EXPORT_PASSES=depth,normal,...` adds passes to the picture.
    let mut passes = vec![ImagePass::Beauty];
    for name in std::env::var("SPACE3D_EXPORT_PASSES")
        .unwrap_or_default()
        .split(',')
    {
        if let Some(pass) = ImagePass::ALL
            .into_iter()
            .find(|&p| render_pass(p).name() == name.trim() && p != ImagePass::Beauty)
        {
            passes.push(pass);
        }
    }
    Some(ImageRequest {
        path: PathBuf::from(path),
        size: [w.parse().ok()?, h.parse().ok()?],
        passes,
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
        Some(Event::Failed(failure)) => shell.image_failed(failure),
        None => {}
    }
    dev.started && !viewport.exporting()
}
