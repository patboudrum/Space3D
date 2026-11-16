//! Denoising while the render goes on.
//!
//! The tracer keeps drawing samples on the caller's thread; [`ProgressiveDenoiser`] takes
//! [`Snapshot`]s of it (one GPU read each), denoises them on a worker thread and hands back the
//! newest finished picture. The render never waits for the filter, a snapshot that arrives while
//! the worker is busy replaces the one waiting (only the freshest is worth filtering), and
//! [`ProgressiveDenoiser::cancel`] drops everything, in flight included.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use super::{DenoiseError, DenoiseInput, Denoised, Denoiser};
use crate::readback::Snapshot;
use crate::tracer::{PtError, Render};

/// When to take a snapshot: after `first` samples, then each time the count has grown by
/// `growth` since the last one (2 = at 2, 4, 8, 16, ...). Noise falls as `1 / sqrt(samples)`, so
/// a filter run is worth the most early on; later runs are spaced out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cadence {
    /// Samples per pixel before the first run (at least 1).
    pub first: u32,
    /// Factor between two runs (above 1; smaller values are taken as 1.1).
    pub growth: f32,
}

impl Default for Cadence {
    fn default() -> Self {
        Self {
            first: 2,
            growth: 2.0,
        }
    }
}

impl Cadence {
    /// True when a render at `samples` per pixel is due for a run, `last` being the count of the
    /// previous snapshot (`None` before the first).
    pub fn due(&self, samples: u32, last: Option<u32>) -> bool {
        match last {
            None => samples >= self.first.max(1),
            Some(last) => {
                let next = (f64::from(last) * f64::from(self.growth.max(1.1))).ceil();
                f64::from(samples) >= next && samples > last
            }
        }
    }
}

/// A denoised picture and the render's state when it was taken.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// Complete samples per pixel the snapshot held.
    pub samples: u32,
    /// Image size in pixels.
    pub size: [u32; 2],
    /// The filtered picture.
    pub image: Denoised,
}

#[derive(Default)]
struct State {
    /// The snapshot waiting for the worker (only ever the newest).
    pending: Option<Snapshot>,
    /// What the worker is filtering now.
    busy: bool,
    /// Finished and not yet taken; a newer one replaces it.
    result: Option<Result<Frame, DenoiseError>>,
    /// Bumped by `cancel`: a result from an older generation is dropped.
    generation: u64,
    quit: bool,
}

struct Shared {
    state: Mutex<State>,
    wake: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Denoises snapshots of a running render on a worker thread.
pub struct ProgressiveDenoiser {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
    /// When snapshots are taken by [`Self::update`].
    pub cadence: Cadence,
    last: Option<u32>,
}

impl ProgressiveDenoiser {
    /// Starts the worker thread with `denoiser`.
    pub fn new(denoiser: Denoiser, cadence: Cadence) -> std::io::Result<Self> {
        let shared = Arc::new(Shared {
            state: Mutex::default(),
            wake: Condvar::new(),
        });
        let worker = {
            let shared = shared.clone();
            std::thread::Builder::new()
                .name("space3d-denoise".into())
                .spawn(move || work(&shared, &denoiser))?
        };
        Ok(Self {
            shared,
            worker: Some(worker),
            cadence,
            last: None,
        })
    }

    /// Queues `snapshot`, replacing the one still waiting if there is one.
    pub fn submit(&self, snapshot: Snapshot) {
        self.shared.lock().pending = Some(snapshot);
        self.shared.wake.notify_one();
    }

    /// True while a snapshot waits or is being filtered.
    pub fn busy(&self) -> bool {
        let s = self.shared.lock();
        s.busy || s.pending.is_some()
    }

    /// The newest finished picture, once (`None` when there is nothing new). A failure is
    /// reported here as well.
    pub fn take(&self) -> Option<Result<Frame, DenoiseError>> {
        self.shared.lock().result.take()
    }

    /// Drops the waiting snapshot and any result, and makes the one in flight vanish when it
    /// ends (a filter run cannot be interrupted).
    pub fn cancel(&mut self) {
        let mut s = self.shared.lock();
        s.generation += 1;
        s.pending = None;
        s.result = None;
        self.last = None;
    }

    /// Call between render steps. Takes a snapshot of `render` and queues it when the cadence
    /// says so (or when `done` and the final picture was not queued yet), unless the worker is
    /// still busy, in which case nothing is read back; returns whether it did.
    pub fn update(&mut self, render: &Render, done: bool) -> Result<bool, PtError> {
        let samples = render.samples_done();
        let due = self.cadence.due(samples, self.last)
            || (done && samples > 0 && self.last != Some(samples));
        // While the worker is busy a snapshot would only wait; the final one is the exception.
        if !due || (self.busy() && !done) {
            return Ok(false);
        }
        self.submit(render.snapshot()?);
        self.last = Some(samples);
        Ok(true)
    }
}

impl Drop for ProgressiveDenoiser {
    fn drop(&mut self) {
        {
            let mut s = self.shared.lock();
            s.quit = true;
            s.pending = None;
        }
        self.shared.wake.notify_one();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn work(shared: &Shared, denoiser: &Denoiser) {
    loop {
        let (snapshot, generation) = {
            let mut s = shared.lock();
            loop {
                if s.quit {
                    return;
                }
                if let Some(snapshot) = s.pending.take() {
                    s.busy = true;
                    break (snapshot, s.generation);
                }
                s = shared.wake.wait(s).unwrap_or_else(PoisonError::into_inner);
            }
        };
        let input = DenoiseInput {
            size: snapshot.size,
            color: &snapshot.color,
            features: &snapshot.features,
        };
        let frame = denoiser.run(&input).map(|image| Frame {
            samples: snapshot.samples,
            size: snapshot.size,
            image,
        });
        let mut s = shared.lock();
        s.busy = false;
        if s.generation == generation {
            s.result = Some(frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cadence_doubles() {
        let c = Cadence::default();
        assert!(!c.due(1, None));
        assert!(c.due(2, None));
        assert!(!c.due(3, Some(2)));
        assert!(c.due(4, Some(2)));
        assert!(c.due(9, Some(2)), "late is still due");
        assert!(!c.due(4, Some(4)));
    }

    #[test]
    fn a_growth_of_one_still_moves() {
        let c = Cadence {
            first: 0,
            growth: 1.0,
        };
        assert!(c.due(1, None));
        assert!(!c.due(5, Some(5)));
        assert!(c.due(6, Some(5)));
    }
}
