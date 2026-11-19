//! Cancellation and progress of a long [`boolean`](super::boolean).
//!
//! A handle shared between the thread that computes and the one that watches (ADR-0140). It wraps
//! the cancellation token and the progress reporter of the boolean library without exposing
//! either: the library stays replaceable behind [`boolean_with_control`](super::boolean_with_control).

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use manifold_rust::cancel::CancelToken;
use manifold_rust::progress::{Phase, ProgressReporter};

/// Share of the whole run spent converting the operands, before the engine starts.
const PREPARE_SHARE: f32 = 0.05;
/// Share of the whole run the engine may use; the rest is the conversion of its result.
const ENGINE_SHARE: f32 = 0.85;
/// Phases of the robust engine, in the order it runs them.
const ROBUST_PHASES: f32 = 9.0;

/// Handle to one running boolean: ask it to stop, read how far it is. Clones share the same state.
///
/// Cancellation is sticky: a cancelled handle cannot be reused, make a new one for the next run.
#[derive(Debug, Clone, Default)]
pub struct BooleanControl {
    token: CancelToken,
    /// Fraction done, as the bits of an `f32` in `0..=1` (those order like the integers).
    progress: Arc<AtomicU32>,
}

impl BooleanControl {
    /// A fresh handle: not cancelled, 0 % done.
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks the run to stop as soon as it can. Callable from any thread.
    pub fn cancel(&self) {
        self.token.cancel();
    }

    /// `true` once [`cancel`](Self::cancel) was called.
    pub fn is_cancelled(&self) -> bool {
        self.token.is_cancelled()
    }

    /// How far the run is, in `0..=1`. Never goes back; stays put during the stages whose length
    /// the engine cannot tell (the exact-arithmetic engine reports none).
    pub fn progress(&self) -> f32 {
        f32::from_bits(self.progress.load(Ordering::Relaxed))
    }

    pub(super) fn token(&self) -> &CancelToken {
        &self.token
    }

    pub(super) fn set(&self, fraction: f32) {
        let fraction = fraction.clamp(0.0, 1.0);
        self.progress
            .fetch_max(fraction.to_bits(), Ordering::Relaxed);
    }

    /// Operands converted: the engine starts.
    pub(super) fn prepared(&self) {
        self.set(PREPARE_SHARE);
    }

    /// Engine finished: its result is being converted back.
    pub(super) fn engine_done(&self) {
        self.set(PREPARE_SHARE + ENGINE_SHARE);
    }

    /// The reporter to hand to the engine; it feeds this handle.
    pub(super) fn reporter(&self) -> ProgressReporter {
        let control = self.clone();
        ProgressReporter::new(move |phase, fraction| {
            let position = phase.pipeline_position();
            // Only the robust engine's phases are comparable; the others report no length.
            if phase == Phase::ExactBoolean || phase == Phase::Minkowski || position >= 9 {
                return;
            }
            let within = fraction.unwrap_or(0.0) as f32;
            let done = (position as f32 + within) / ROBUST_PHASES;
            control.set(PREPARE_SHARE + ENGINE_SHARE * done);
        })
    }
}
