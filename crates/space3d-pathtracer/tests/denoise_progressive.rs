//! Denoising a render while it goes on: snapshots, the worker thread, the cadence, cancelling.

mod common;

use std::time::{Duration, Instant};

use common::*;
use glam::{DMat4, DVec3};
use space3d_mesh::primitives;
use space3d_pathtracer::{
    Backend, Cadence, DenoiseInput, Denoiser, Features, Frame, PathTracer, Progress,
    ProgressiveDenoiser, PtCamera, PtObject, PtScene, Render, Snapshot,
};
use space3d_spacekit::LightKind;

const W: u32 = 64;
const H: u32 = 48;

fn scene() -> (PtScene, PtCamera) {
    let scene = PtScene {
        objects: vec![
            PtObject::new(
                flat(primitives::uv_sphere(1.0, 32, 16)),
                DMat4::from_translation(DVec3::Y),
                1,
            ),
            PtObject::new(plane(20.0), DMat4::IDENTITY, 2),
        ],
        materials: vec![matte([0.8, 0.2, 0.2]), matte([0.3, 0.7, 0.3])],
        lights: vec![light(
            LightKind::Sun,
            DVec3::ZERO,
            DVec3::new(-0.5, -0.8, -0.3),
            |l| {
                l.intensity = 2.0;
                l.size = 3.0;
            },
        )],
        sky: [0.3, 0.4, 0.6],
        smooth_angle: space3d_pathtracer::DEFAULT_SMOOTH_ANGLE,
        ..PtScene::default()
    };
    let camera = PtCamera::look_at(
        DVec3::new(0.0, 2.5, 5.0),
        DVec3::new(0.0, 0.8, 0.0),
        DVec3::Y,
        45f64.to_radians(),
    );
    (scene, camera)
}

fn begin(gpu: &(wgpu::Device, wgpu::Queue), samples: u32) -> Render {
    let (scene, camera) = scene();
    PathTracer::new(&gpu.0, &gpu.1)
        .begin(&scene, &camera, &options(W, H, samples))
        .expect("begin")
}

fn rmse(a: &[[f32; 4]], b: &[[f32; 4]]) -> f32 {
    let sum: f32 = a
        .iter()
        .zip(b)
        .map(|(p, q)| (0..3).map(|c| (p[c] - q[c]).powi(2)).sum::<f32>())
        .sum();
    (sum / (a.len() * 3) as f32).sqrt()
}

/// Waits for the worker to go idle (a second is plenty for 64 x 48).
fn wait_idle(d: &ProgressiveDenoiser) {
    let start = Instant::now();
    while d.busy() {
        assert!(start.elapsed() < Duration::from_secs(60), "worker stuck");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn denoiser() -> ProgressiveDenoiser {
    // The built-in filter: deterministic, and present on every machine.
    ProgressiveDenoiser::new(Denoiser::atrous(), Cadence::default()).expect("thread")
}

#[test]
fn a_snapshot_is_the_image_and_the_guides_of_one_read() {
    let Some(gpu) = device() else { return };
    let mut job = begin(&gpu, 4);
    job.finish();
    let s = job.snapshot().unwrap();
    assert_eq!((s.size, s.samples), ([W, H], 4));
    assert_eq!(s.color, job.read_linear().unwrap());
    assert_eq!(s.features, job.read_features().unwrap());
    assert!(s.features.variance.is_some());
}

/// Renders step by step with `d` denoising on the way; every run is waited for so that every
/// picture is seen (a result a newer one overtakes is lost by design: `a_busy_worker...` and
/// `the_newest...` cover that). Returns the queued sample counts, the frames, the final snapshot.
fn progressive(
    gpu: &(wgpu::Device, wgpu::Queue),
    d: &mut ProgressiveDenoiser,
    samples: u32,
) -> (Vec<u32>, Vec<Frame>, Snapshot) {
    let mut job = begin(gpu, samples);
    let (mut frames, mut queued) = (vec![], vec![]);
    loop {
        let done = job.step() == Progress::Done;
        if d.update(&job, done).unwrap() {
            queued.push(job.samples_done());
            wait_idle(d);
        }
        frames.extend(d.take().map(|f| f.expect("frame")));
        if done {
            return (queued, frames, job.snapshot().unwrap());
        }
    }
}

#[test]
fn frames_arrive_in_order_and_the_last_is_the_finished_render() {
    let Some(gpu) = device() else { return };
    let (queued, frames, snap) = progressive(&gpu, &mut denoiser(), 16);
    // The cadence queues 2, 4, 8, 16: the final picture is always among them.
    assert_eq!(queued, [2, 4, 8, 16]);
    assert_eq!(frames.iter().map(|f| f.samples).collect::<Vec<_>>(), queued);
    let last = frames.last().unwrap();
    assert_eq!(last.size, [W, H]);

    // Same picture as denoising the finished render in one go.
    let direct = Denoiser::atrous()
        .run(&DenoiseInput {
            size: snap.size,
            color: &snap.color,
            features: &snap.features,
        })
        .unwrap();
    assert_eq!(last.image.pixels, direct.pixels);
}

#[test]
fn the_early_pictures_beat_the_raw_sum_of_the_same_samples() {
    let Some(gpu) = device() else { return };
    // OIDN when installed (a real gain up to 8 samples), else the built-in filter (a gain only
    // on the first picture: its blur outweighs the noise left from 4 samples on).
    let oidn = Denoiser::auto().backend() == Backend::Oidn;
    let mut d = ProgressiveDenoiser::new(Denoiser::auto(), Cadence::default()).unwrap();
    let (_, frames, _) = progressive(&gpu, &mut d, 16);
    let (s, c) = scene();
    let truth = render(&gpu, &s, &c, &options(W, H, 256));
    for (i, f) in frames.iter().enumerate() {
        // Same seed, same accumulation: the render stopped at `f.samples`.
        let raw = render(&gpu, &s, &c, &options(W, H, f.samples));
        let (r, den) = (rmse(&raw, &truth), rmse(&f.image.pixels, &truth));
        eprintln!(
            "{:?} {:>2} samples: raw {r:.4}, denoised {den:.4}",
            f.image.backend, f.samples
        );
        if i == 0 || (oidn && f.samples <= 8) {
            assert!(den < r * 0.95, "{} samples: {den} vs {r}", f.samples);
        }
    }
}

#[test]
fn a_busy_worker_costs_the_render_no_read() {
    let Some(gpu) = device() else { return };
    let mut job = begin(&gpu, 8);
    job.finish();
    let mut d = denoiser();
    // Fill the worker: it holds one snapshot, another waits.
    let snap = job.snapshot().unwrap();
    d.submit(snap.clone());
    d.submit(snap);
    assert!(d.busy());
    // Not due while busy, whatever the cadence says.
    d.cadence = Cadence {
        first: 1,
        growth: 1.1,
    };
    assert!(!d.update(&job, false).unwrap());
    wait_idle(&d);
    assert!(d.update(&job, false).unwrap(), "idle again: due");
    assert!(!d.update(&job, false).unwrap(), "same count: not due");
}

#[test]
fn the_newest_snapshot_replaces_the_one_waiting() {
    let Some(gpu) = device() else { return };
    let mut job = begin(&gpu, 4);
    job.finish();
    let base = job.snapshot().unwrap();
    let d = denoiser();
    for samples in [1, 2, 3] {
        d.submit(Snapshot {
            samples,
            ..base.clone()
        });
    }
    wait_idle(&d);
    // Whatever ran in between, the last one submitted is what comes out.
    assert_eq!(d.take().unwrap().unwrap().samples, 3);
    assert!(d.take().is_none(), "taken once");
}

/// A flat picture big enough for the built-in filter to need a good while.
fn big() -> Snapshot {
    let n = 1200 * 900;
    Snapshot {
        size: [1200, 900],
        samples: 7,
        color: vec![[0.5, 0.4, 0.3, 1.0]; n],
        features: Features {
            albedo: vec![[0.5; 3]; n],
            normal: vec![[0.0, 1.0, 0.0]; n],
            variance: None,
        },
    }
}

#[test]
fn cancelling_drops_the_queue_and_the_run_in_flight() {
    let Some(gpu) = device() else { return };
    let mut job = begin(&gpu, 4);
    job.finish();
    let base = job.snapshot().unwrap();
    let mut d = denoiser();
    // One run in flight (the picture is big, the worker has started long before the cancel) and
    // one waiting: both go.
    d.submit(big());
    std::thread::sleep(Duration::from_millis(30));
    assert!(d.busy(), "the run should still be going");
    d.submit(base.clone());
    d.cancel();
    wait_idle(&d);
    assert!(d.take().is_none());
    // A finished result is dropped too, and the worker still works afterwards.
    d.submit(base.clone());
    wait_idle(&d);
    d.cancel();
    assert!(d.take().is_none());
    d.submit(base);
    wait_idle(&d);
    assert!(d.take().unwrap().is_ok());
}

#[test]
fn the_final_picture_is_queued_even_off_the_cadence() {
    let Some(gpu) = device() else { return };
    // 10 samples: the cadence stops at 8, the end of the render adds 10.
    let (queued, frames, _) = progressive(&gpu, &mut denoiser(), 10);
    assert_eq!(queued, [2, 4, 8, 10]);
    assert_eq!(frames.last().unwrap().samples, 10);
}

#[test]
fn a_failure_is_reported_not_swallowed() {
    let Some(gpu) = device() else { return };
    let mut job = begin(&gpu, 2);
    job.finish();
    let mut bad = job.snapshot().unwrap();
    bad.color.pop();
    let d = denoiser();
    d.submit(bad);
    wait_idle(&d);
    assert!(d.take().unwrap().is_err());
}

#[test]
fn dropping_while_busy_does_not_hang() {
    let Some(gpu) = device() else { return };
    let mut job = begin(&gpu, 2);
    job.finish();
    let snap = job.snapshot().unwrap();
    let d = denoiser();
    d.submit(snap.clone());
    d.submit(snap);
    drop(d);
}
