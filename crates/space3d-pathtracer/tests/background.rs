//! The render on its own thread (P7.7): same picture as a synchronous render, a cancel that
//! returns, a caller that never waits, failures reported rather than propagated.

mod common;

use std::time::{Duration, Instant};

use common::*;
use glam::{DMat4, DVec3};
use space3d_pathtracer::{
    BackgroundRender, CpuRender, Engine, PathTracer, Phase, PtCamera, PtError, PtObject, PtScene,
    Publish, RenderOptions,
};

fn scene() -> PtScene {
    PtScene {
        objects: vec![
            PtObject::new(plane(30.0), DMat4::IDENTITY, 1),
            PtObject::new(sphere(0.8), DMat4::from_translation(DVec3::Y * 0.8), 1),
        ],
        materials: vec![matte([0.7, 0.5, 0.4])],
        sky: [0.4, 0.5, 0.7],
        ..PtScene::default()
    }
}

fn camera() -> PtCamera {
    PtCamera::look_at(
        DVec3::new(0.0, 2.0, 5.0),
        DVec3::new(0.0, 0.6, 0.0),
        DVec3::Y,
        40f64.to_radians(),
    )
}

/// Waits until the worker has stopped, polling its state; returns the slowest poll.
fn wait(job: &BackgroundRender, limit: Duration) -> Duration {
    wait_taking(job, limit, false)
}

/// Same, and takes the pictures and snapshots as they come, like an interface would.
fn wait_taking(job: &BackgroundRender, limit: Duration, take: bool) -> Duration {
    let start = Instant::now();
    let mut slowest = Duration::ZERO;
    while !job.state().phase.finished() {
        let t = Instant::now();
        let _ = job.state();
        if take {
            let _ = (job.take_raw(), job.take_snapshot());
        }
        slowest = slowest.max(t.elapsed());
        assert!(start.elapsed() < limit, "the render did not finish");
        std::thread::sleep(Duration::from_millis(2));
    }
    slowest
}

fn cpu_job(samples: u32, size: [u32; 2], publish: Publish) -> BackgroundRender {
    let options = RenderOptions {
        size,
        samples,
        tile: 16,
        ..RenderOptions::default()
    };
    BackgroundRender::spawn(
        move || {
            Ok(Engine::Cpu(CpuRender::begin(
                &scene(),
                &camera(),
                &options,
            )?))
        },
        publish,
    )
    .expect("spawn")
}

#[test]
fn a_render_runs_to_its_end_and_publishes_the_picture_and_a_snapshot() {
    let job = cpu_job(8, [64, 48], Publish::default());
    job.set_snapshots(true);
    wait(&job, Duration::from_secs(60));
    let state = job.state();
    assert_eq!(state.phase, Phase::Done);
    assert_eq!((state.samples, state.progress), (8, 1.0));
    assert!(state.triangles > 0);
    let picture = job
        .take_raw()
        .expect("the last picture is always published");
    assert_eq!((picture.samples, picture.rgba.len()), (8, 64 * 48 * 4));
    assert!(picture.rgba.iter().any(|&b| b > 0), "a black picture");
    let snapshot = job.take_snapshot().expect("a snapshot of the end");
    assert_eq!((snapshot.samples, snapshot.size), (8, [64, 48]));
    assert!(
        job.take_raw().is_none() && job.take_snapshot().is_none(),
        "taken once"
    );
}

#[test]
fn no_snapshot_is_made_unless_asked() {
    let job = cpu_job(4, [32, 24], Publish::default());
    wait(&job, Duration::from_secs(60));
    assert!(job.take_snapshot().is_none());
}

#[test]
fn a_cancel_stops_the_render_and_keeps_the_picture_so_far() {
    // Far too long to finish by itself within the test.
    let job = cpu_job(100_000, [64, 48], Publish::default());
    job.set_snapshots(true);
    let start = Instant::now();
    while job.state().samples < 3 {
        assert!(start.elapsed() < Duration::from_secs(60), "no progress");
        std::thread::sleep(Duration::from_millis(5));
    }
    let asked = Instant::now();
    job.cancel();
    wait(&job, Duration::from_secs(10));
    assert!(
        asked.elapsed() < Duration::from_secs(5),
        "the cancel is slow"
    );
    let state = job.state();
    assert_eq!(state.phase, Phase::Cancelled);
    assert!(state.samples >= 3 && state.samples < 100_000);
    assert!(state.progress < 1.0);
    let picture = job.take_raw().expect("the picture so far stays");
    assert_eq!(picture.samples, state.samples);
    assert_eq!(
        job.take_snapshot().expect("denoised one last time").samples,
        state.samples
    );
}

#[test]
fn the_caller_is_never_made_to_wait() {
    // Pictures and snapshots as often as possible, on a render that keeps the worker busy.
    let publish = Publish {
        picture_every: Duration::ZERO,
        ..Publish::default()
    };
    let job = cpu_job(24, [160, 120], publish);
    job.set_snapshots(true);
    let slowest = wait_taking(&job, Duration::from_secs(120), true);
    assert!(
        slowest < Duration::from_millis(50),
        "a poll took {slowest:?}"
    );
}

#[test]
fn dropping_the_handle_cancels_and_joins() {
    let job = cpu_job(100_000, [64, 48], Publish::default());
    std::thread::sleep(Duration::from_millis(50));
    let start = Instant::now();
    drop(job);
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_failure_or_a_crash_is_a_phase_not_a_panic() {
    let bad = BackgroundRender::spawn(|| Err(PtError::Size(0, 0)), Publish::default()).unwrap();
    wait(&bad, Duration::from_secs(10));
    assert!(matches!(bad.state().phase, Phase::Failed(m) if m.contains("size")));
    let crash = BackgroundRender::spawn(|| panic!("boom"), Publish::default()).unwrap();
    wait(&crash, Duration::from_secs(10));
    assert!(matches!(crash.state().phase, Phase::Failed(_)));
}

#[test]
fn a_new_listener_gets_a_snapshot_at_once() {
    let job = cpu_job(100_000, [32, 24], Publish::default());
    let start = Instant::now();
    while job.state().samples < 2 {
        assert!(start.elapsed() < Duration::from_secs(60), "no progress");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(job.take_snapshot().is_none());
    job.set_snapshots(true);
    job.snapshot_now();
    while job.take_snapshot().is_none() {
        assert!(start.elapsed() < Duration::from_secs(60), "no snapshot");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_gpu_render_on_a_thread_equals_the_synchronous_one() {
    let Some(gpu) = device() else {
        eprintln!("no adapter: skipped");
        return;
    };
    let options = RenderOptions {
        size: [64, 48],
        samples: 6,
        tile: 32,
        ..RenderOptions::default()
    };
    let tracer = std::sync::Arc::new(PathTracer::new(&gpu.0, &gpu.1));
    let mut sync = tracer.begin(&scene(), &camera(), &options).expect("begin");
    sync.finish();
    let expected = sync.read_srgb8().expect("read");
    let on_thread = tracer.clone();
    let job = BackgroundRender::spawn(
        move || {
            Ok(Engine::Gpu(on_thread.begin(
                &scene(),
                &camera(),
                &options,
            )?))
        },
        Publish::default(),
    )
    .expect("spawn");
    wait(&job, Duration::from_secs(120));
    assert_eq!(job.state().phase, Phase::Done);
    assert_eq!(job.take_raw().expect("picture").rgba, expected);
}

#[test]
fn a_denoiser_started_after_the_end_still_gets_a_snapshot() {
    let job = cpu_job(3, [32, 24], Publish::default());
    wait(&job, Duration::from_secs(60));
    assert!(job.take_snapshot().is_none());
    job.set_snapshots(true);
    job.snapshot_now();
    let start = Instant::now();
    let snapshot = loop {
        if let Some(s) = job.take_snapshot() {
            break s;
        }
        assert!(start.elapsed() < Duration::from_secs(5), "no snapshot");
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(snapshot.samples, 3);
    let dropped = Instant::now();
    drop(job);
    assert!(
        dropped.elapsed() < Duration::from_secs(2),
        "the idle worker is slow to leave"
    );
}
