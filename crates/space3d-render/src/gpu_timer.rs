//! GPU time per stage of a frame, from timestamp queries (P9.5 extra).
//!
//! The frame is stamped at four marks (start, after the shadow maps, after the main pass, end).
//! The result is read back without waiting: it is the **latest finished** measurement, a frame
//! or two old, and a frame is simply not measured while the previous read-back is in flight.
//! Without the device features (see `space3d_platform::optional_features`) there is no timer.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use wgpu::{
    Buffer, BufferDescriptor, BufferUsages, CommandEncoder, Device, Features, MapMode, QuerySet,
    QuerySetDescriptor, QueryType, Queue,
};

/// A moment of the frame that gets a timestamp.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Mark {
    /// First command of the frame.
    Start = 0,
    /// Shadow maps recorded.
    Shadows = 1,
    /// Main pass recorded.
    Scene = 2,
    /// Overlays and post-processing recorded.
    End = 3,
}

const MARKS: usize = 4;
const BYTES: u64 = (MARKS * 8) as u64;

/// GPU milliseconds of the stages of one frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GpuTimes {
    /// Shadow maps (sun cascades and lamps).
    pub shadows_ms: f32,
    /// Main pass: objects, instances, sky, grid.
    pub scene_ms: f32,
    /// Atmospheres, flares, depth of field, fog, bloom, TAA.
    pub post_ms: f32,
}

impl GpuTimes {
    /// Whole frame on the GPU.
    pub fn total_ms(&self) -> f32 {
        self.shadows_ms + self.scene_ms + self.post_ms
    }

    /// Converts four raw ticks; `period` is the nanoseconds per tick.
    fn from_ticks(ticks: [u64; MARKS], period: f32) -> Self {
        let ms = |a: Mark, b: Mark| {
            let ticks = ticks[b as usize].saturating_sub(ticks[a as usize]);
            (ticks as f64 * f64::from(period) / 1e6) as f32
        };
        Self {
            shadows_ms: ms(Mark::Start, Mark::Shadows),
            scene_ms: ms(Mark::Shadows, Mark::Scene),
            post_ms: ms(Mark::Scene, Mark::End),
        }
    }
}

#[derive(Default)]
struct Shared {
    /// A read-back is in flight: the next frame is not measured.
    busy: AtomicBool,
    latest: Mutex<Option<GpuTimes>>,
}

pub(crate) struct GpuTimer {
    set: QuerySet,
    resolve: Buffer,
    read: Buffer,
    period: f32,
    shared: Arc<Shared>,
    /// This frame is being measured.
    active: bool,
}

impl GpuTimer {
    /// `None` when the device was created without timestamp support.
    pub fn new(device: &Device, queue: &Queue) -> Option<Self> {
        let needed = Features::TIMESTAMP_QUERY | Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        if !device.features().contains(needed) {
            return None;
        }
        let buffer = |label, usage| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size: BYTES,
                usage,
                mapped_at_creation: false,
            })
        };
        Some(Self {
            set: device.create_query_set(&QuerySetDescriptor {
                label: Some("frame_timestamps"),
                ty: QueryType::Timestamp,
                count: MARKS as u32,
            }),
            resolve: buffer(
                "frame_timestamps_resolve",
                BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC,
            ),
            read: buffer(
                "frame_timestamps_read",
                BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            ),
            period: queue.get_timestamp_period(),
            shared: Arc::new(Shared::default()),
            active: false,
        })
    }

    /// Starts a frame; it is measured unless the last read-back is still running.
    pub fn begin(&mut self, encoder: &mut CommandEncoder) {
        self.active = !self.shared.busy.load(Ordering::Acquire);
        self.mark(encoder, Mark::Start);
    }

    /// Stamps `mark` (nothing when this frame is not measured).
    pub fn mark(&self, encoder: &mut CommandEncoder, mark: Mark) {
        if self.active {
            encoder.write_timestamp(&self.set, mark as u32);
        }
    }

    /// Stamps the end of the frame and queues the copy to the read-back buffer.
    pub fn finish(&self, encoder: &mut CommandEncoder) {
        if !self.active {
            return;
        }
        self.mark(encoder, Mark::End);
        encoder.resolve_query_set(&self.set, 0..MARKS as u32, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.read, 0, BYTES);
    }

    /// After the submit: asks for the read-back of a measured frame.
    pub fn read_back(&mut self) {
        if !std::mem::take(&mut self.active) {
            return;
        }
        self.shared.busy.store(true, Ordering::Release);
        let (shared, buffer, period) = (Arc::clone(&self.shared), self.read.clone(), self.period);
        self.read.map_async(MapMode::Read, .., move |result| {
            if result.is_ok() {
                let mut ticks = [0u64; MARKS];
                if let Ok(view) = buffer.slice(..).get_mapped_range() {
                    let (words, _) = view.as_chunks::<8>();
                    for (tick, bytes) in ticks.iter_mut().zip(words) {
                        *tick = u64::from_le_bytes(*bytes);
                    }
                    drop(view);
                    if let Ok(mut latest) = shared.latest.lock() {
                        *latest = Some(GpuTimes::from_ticks(ticks, period));
                    }
                }
                buffer.unmap();
            }
            shared.busy.store(false, Ordering::Release);
        });
    }

    /// The latest finished measurement (drives the pending read-back without blocking).
    pub fn latest(&self, device: &Device) -> Option<GpuTimes> {
        let _ = device.poll(wgpu::PollType::Poll);
        self.shared.latest.lock().ok().and_then(|latest| *latest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_become_milliseconds_per_stage() {
        // 52 ns per tick: 1 ms is 19 231 ticks.
        let times = GpuTimes::from_ticks([1000, 1000 + 19_231, 1000 + 59_231, 1000 + 79_231], 52.0);
        assert!((times.shadows_ms - 1.0).abs() < 0.01, "{times:?}");
        assert!((times.scene_ms - 2.08).abs() < 0.01, "{times:?}");
        assert!((times.post_ms - 1.04).abs() < 0.01, "{times:?}");
        assert!((times.total_ms() - 4.12).abs() < 0.02);
    }

    #[test]
    fn a_counter_that_goes_backwards_gives_zero_not_a_huge_time() {
        let times = GpuTimes::from_ticks([500, 400, 300, 200], 1.0);
        assert_eq!(times, GpuTimes::default());
    }
}
