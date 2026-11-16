//! A render on its own thread: the caller never waits for the tracer.
//!
//! [`BackgroundRender`] builds the scene's acceleration structure, draws every tile-sample and
//! reads the picture back on a worker thread. The caller only polls: [`BackgroundRender::state`]
//! (phase, progress), [`BackgroundRender::take_raw`] (the picture so far as 8-bit sRGB) and
//! [`BackgroundRender::take_snapshot`] (image and guides for a denoiser). Nothing the caller
//! calls waits for a GPU job or a BVH build: the shared lock is only held to swap small values.
//! [`BackgroundRender::cancel`] takes effect after the step in flight (one tile-sample); the
//! picture drawn so far is published a last time, so it stays on screen and can be denoised.
//! The worker then waits, still holding the render, to make a snapshot for a denoiser that is
//! started later; dropping the handle ends it.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::cpu::CpuRender;
use crate::denoise::Cadence;
use crate::readback::Snapshot;
use crate::tracer::{Progress, PtError, Render};

/// A render, on the GPU or on the CPU.
pub enum Engine {
    /// The compute-shader tracer.
    Gpu(Render),
    /// The rayon fallback.
    Cpu(CpuRender),
}

impl Engine {
    fn step(&mut self) -> Progress {
        match self {
            Self::Gpu(r) => r.step(),
            Self::Cpu(r) => r.step(),
        }
    }

    fn samples_done(&self) -> u32 {
        match self {
            Self::Gpu(r) => r.samples_done(),
            Self::Cpu(r) => r.samples_done(),
        }
    }

    fn triangle_count(&self) -> usize {
        match self {
            Self::Gpu(r) => r.triangle_count(),
            Self::Cpu(r) => r.triangle_count(),
        }
    }

    fn snapshot(&self) -> Result<Snapshot, PtError> {
        match self {
            Self::Gpu(r) => r.snapshot(),
            Self::Cpu(r) => Ok(r.snapshot()),
        }
    }

    fn read_srgb8(&self) -> Result<Vec<u8>, PtError> {
        match self {
            Self::Gpu(r) => r.read_srgb8(),
            Self::Cpu(r) => Ok(r.read_srgb8()),
        }
    }
}

/// Where a background render is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    /// Building the scene's structures (nothing to show yet; cannot be interrupted).
    Preparing,
    /// Drawing samples.
    Running,
    /// Every sample is drawn.
    Done,
    /// Stopped on request; the picture so far was published.
    Cancelled,
    /// It could not start or go on.
    Failed(String),
}

impl Phase {
    /// Whether the worker has stopped for good.
    pub fn finished(&self) -> bool {
        !matches!(self, Self::Preparing | Self::Running)
    }
}

/// What the worker has done so far.
#[derive(Debug, Clone, PartialEq)]
pub struct BackgroundState {
    /// Where it is.
    pub phase: Phase,
    /// Share of the tile-samples drawn, `0..=1`.
    pub progress: f32,
    /// Complete samples per pixel drawn.
    pub samples: u32,
    /// Triangles of the scene, once prepared (0 before).
    pub triangles: usize,
}

/// The picture so far, as 8-bit sRGB RGBA.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Complete samples per pixel it holds.
    pub samples: u32,
    /// Pixels, row by row from the top.
    pub rgba: Vec<u8>,
}

/// When the worker publishes what it has drawn.
#[derive(Debug, Clone, Copy)]
pub struct Publish {
    /// Shortest delay between two pictures (the last one is always published).
    pub picture_every: Duration,
    /// When a snapshot is made for the denoiser, if one is wanted.
    pub cadence: Cadence,
}

impl Default for Publish {
    fn default() -> Self {
        Self {
            picture_every: Duration::from_millis(250),
            cadence: Cadence::default(),
        }
    }
}

struct Out {
    state: BackgroundState,
    picture: Option<Picture>,
    snapshot: Option<Snapshot>,
}

struct Shared {
    cancel: AtomicBool,
    /// The handle is gone: the worker leaves even when it is idle.
    quit: AtomicBool,
    /// Snapshots are made (a denoiser is listening).
    snapshots: AtomicBool,
    /// Make one at the next step, cadence or not (a new denoiser started).
    snapshot_now: AtomicBool,
    out: Mutex<Out>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Out> {
        self.out.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set_phase(&self, phase: Phase) {
        self.lock().state.phase = phase;
    }
}

/// A render running on its own thread. Dropping it cancels it and waits for the step in flight.
pub struct BackgroundRender {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

impl BackgroundRender {
    /// Starts the worker, which first runs `prepare` (build the scene's structures) and then
    /// draws every sample.
    pub fn spawn(
        prepare: impl FnOnce() -> Result<Engine, PtError> + Send + 'static,
        publish: Publish,
    ) -> std::io::Result<Self> {
        let shared = Arc::new(Shared {
            cancel: AtomicBool::new(false),
            quit: AtomicBool::new(false),
            snapshots: AtomicBool::new(false),
            snapshot_now: AtomicBool::new(false),
            out: Mutex::new(Out {
                state: BackgroundState {
                    phase: Phase::Preparing,
                    progress: 0.0,
                    samples: 0,
                    triangles: 0,
                },
                picture: None,
                snapshot: None,
            }),
        });
        let worker = {
            let shared = shared.clone();
            std::thread::Builder::new()
                .name("space3d-render".into())
                .spawn(move || {
                    let run = catch_unwind(AssertUnwindSafe(|| work(&shared, prepare, publish)));
                    if run.is_err() {
                        shared.set_phase(Phase::Failed("the render thread crashed".into()));
                    }
                })?
        };
        Ok(Self {
            shared,
            worker: Some(worker),
        })
    }

    /// Where the render is.
    pub fn state(&self) -> BackgroundState {
        self.shared.lock().state.clone()
    }

    /// Asks the worker to stop after the step in flight.
    pub fn cancel(&self) {
        self.shared.cancel.store(true, Ordering::Relaxed);
    }

    /// The newest picture, once (`None` when nothing new was published).
    pub fn take_raw(&self) -> Option<Picture> {
        self.shared.lock().picture.take()
    }

    /// The newest snapshot, once. None are made unless [`Self::set_snapshots`] said so.
    pub fn take_snapshot(&self) -> Option<Snapshot> {
        self.shared.lock().snapshot.take()
    }

    /// Whether the worker makes snapshots (at the publishing cadence, and one at the end).
    pub fn set_snapshots(&self, wanted: bool) {
        self.shared.snapshots.store(wanted, Ordering::Relaxed);
    }

    /// Asks for a snapshot at the next step (or at once, when the render is over), whatever the
    /// cadence: a new denoiser needs one.
    pub fn snapshot_now(&self) {
        self.shared.snapshot_now.store(true, Ordering::Relaxed);
    }
}

impl Drop for BackgroundRender {
    fn drop(&mut self) {
        self.cancel();
        self.shared.quit.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            worker.thread().unpark();
            let _ = worker.join();
        }
    }
}

fn work(shared: &Shared, prepare: impl FnOnce() -> Result<Engine, PtError>, publish: Publish) {
    let mut engine = match prepare() {
        Ok(engine) => engine,
        Err(err) => return shared.set_phase(Phase::Failed(err.to_string())),
    };
    {
        let mut out = shared.lock();
        out.state.triangles = engine.triangle_count();
        out.state.phase = Phase::Running;
    }
    let mut last_picture = Instant::now();
    let mut last_snapshot = None;
    let mut done = false;
    loop {
        let cancelled = shared.cancel.load(Ordering::Relaxed);
        if !cancelled && !done {
            done = match engine.step() {
                Progress::Done => true,
                Progress::Running(share) => {
                    shared.lock().state.progress = share;
                    false
                }
            };
        }
        let end = done || cancelled;
        let samples = engine.samples_done();
        {
            let mut out = shared.lock();
            out.state.samples = samples;
            if done {
                out.state.progress = 1.0;
            }
        }
        let fresh = last_snapshot != Some(samples);
        let wanted = shared.snapshots.load(Ordering::Relaxed) && samples > 0;
        let forced = wanted && shared.snapshot_now.swap(false, Ordering::Relaxed);
        let snapshot_due =
            forced || (wanted && fresh && (end || publish.cadence.due(samples, last_snapshot)));
        // The reads and the conversions happen outside the lock.
        let snapshot = if snapshot_due {
            match engine.snapshot() {
                Ok(s) => {
                    last_snapshot = Some(samples);
                    Some(s)
                }
                Err(err) => return shared.set_phase(Phase::Failed(err.to_string())),
            }
        } else {
            None
        };
        if end || last_picture.elapsed() >= publish.picture_every {
            match engine.read_srgb8() {
                Ok(rgba) => {
                    shared.lock().picture = Some(Picture { samples, rgba });
                    last_picture = Instant::now();
                }
                Err(err) => return shared.set_phase(Phase::Failed(err.to_string())),
            }
        }
        let mut out = shared.lock();
        if snapshot.is_some() {
            out.snapshot = snapshot;
        }
        if end {
            out.state.phase = if done { Phase::Done } else { Phase::Cancelled };
            drop(out);
            return idle(shared, &engine);
        }
    }
}

/// After the end: makes the snapshots a denoiser started later asks for, until the handle drops.
fn idle(shared: &Shared, engine: &Engine) {
    while !shared.quit.load(Ordering::Relaxed) {
        let wanted = shared.snapshots.load(Ordering::Relaxed) && engine.samples_done() > 0;
        if wanted && shared.snapshot_now.swap(false, Ordering::Relaxed) {
            match engine.snapshot() {
                Ok(snapshot) => shared.lock().snapshot = Some(snapshot),
                Err(err) => return shared.set_phase(Phase::Failed(err.to_string())),
            }
        }
        std::thread::park_timeout(Duration::from_millis(50));
    }
}
