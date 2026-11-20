//! Stopping and watching a boolean from another thread (ADR-0140).

use std::thread;
use std::time::{Duration, Instant};

use glam::{DMat4, DVec3};
use space3d_mesh::{
    BooleanControl, BooleanOp, HalfEdgeMesh, MeshError, boolean, boolean_with_control, primitives,
};

fn cube() -> HalfEdgeMesh {
    primitives::cube(2.0).unwrap()
}

fn shift(x: f64) -> DMat4 {
    DMat4::from_translation(DVec3::new(x, 0.3, 0.2))
}

/// A heavy operand: ~130 000 triangles, so the engine runs for a while.
fn dense_sphere() -> HalfEdgeMesh {
    primitives::uv_sphere(1.0, 360, 180).unwrap()
}

#[test]
fn a_fresh_handle_is_idle() {
    let control = BooleanControl::new();
    assert!(!control.is_cancelled());
    assert_eq!(control.progress(), 0.0);
}

#[test]
fn clones_share_cancellation_and_progress() {
    let control = BooleanControl::new();
    let other = control.clone();
    other.cancel();
    assert!(control.is_cancelled(), "cancellation is shared");
}

#[test]
fn without_a_handle_the_result_is_the_plain_boolean() {
    let (a, b) = (cube(), cube());
    let plain = boolean(&a, &b, shift(1.0), BooleanOp::Union).unwrap();
    let same = boolean_with_control(&a, &b, shift(1.0), BooleanOp::Union, None).unwrap();
    let watched = BooleanControl::new();
    let with = boolean_with_control(&a, &b, shift(1.0), BooleanOp::Union, Some(&watched)).unwrap();
    for other in [&same, &with] {
        assert_eq!(other.positions(), plain.positions());
        assert_eq!(other.face_count(), plain.face_count());
    }
}

#[test]
fn a_finished_run_reports_full_progress() {
    let control = BooleanControl::new();
    boolean_with_control(
        &cube(),
        &cube(),
        shift(1.0),
        BooleanOp::Difference,
        Some(&control),
    )
    .unwrap();
    assert_eq!(control.progress(), 1.0);
    assert!(!control.is_cancelled());
}

#[test]
fn a_handle_cancelled_beforehand_builds_nothing() {
    let control = BooleanControl::new();
    control.cancel();
    for op in BooleanOp::ALL {
        let result = boolean_with_control(&cube(), &cube(), shift(1.0), op, Some(&control));
        assert_eq!(result.unwrap_err(), MeshError::Cancelled, "{op:?}");
    }
    assert!(control.progress() < 1.0);
}

#[test]
fn cancelling_a_run_in_progress_stops_it() {
    let (a, b) = (dense_sphere(), dense_sphere());
    let control = BooleanControl::new();
    let worker = {
        let control = control.clone();
        thread::spawn(move || {
            boolean_with_control(&a, &b, shift(0.4), BooleanOp::Union, Some(&control))
        })
    };
    // Wait for the engine to start (operands converted), then stop it.
    let deadline = Instant::now() + Duration::from_secs(60);
    while control.progress() < 0.05 && Instant::now() < deadline {
        thread::yield_now();
    }
    assert!(control.progress() >= 0.05, "the run never started");
    control.cancel();
    let result = worker.join().unwrap();
    assert_eq!(result.unwrap_err(), MeshError::Cancelled);
    assert!(control.progress() < 1.0, "a cancelled run is not complete");
}

#[test]
fn progress_never_goes_back_and_ends_at_one() {
    let (a, b) = (dense_sphere(), dense_sphere());
    let control = BooleanControl::new();
    let worker = {
        let control = control.clone();
        thread::spawn(move || {
            boolean_with_control(&a, &b, shift(0.4), BooleanOp::Intersection, Some(&control))
        })
    };
    let mut seen = vec![0.0f32];
    while !worker.is_finished() {
        let now = control.progress();
        assert!(now >= *seen.last().unwrap(), "progress went back");
        seen.push(now);
        thread::sleep(Duration::from_millis(1));
    }
    worker.join().unwrap().unwrap();
    assert_eq!(control.progress(), 1.0);
    assert!(
        seen.iter().any(|&p| p > 0.0 && p < 1.0),
        "no intermediate progress was ever seen: {seen:?}"
    );
}

#[test]
fn stages_share_cancellation_and_split_the_progress() {
    let control = BooleanControl::new();
    let (first, second) = (control.stage(0, 2), control.stage(1, 2));
    let (a, b) = (cube(), cube());

    boolean_with_control(&a, &b, shift(0.5), BooleanOp::Union, Some(&first)).unwrap();
    assert_eq!(
        control.progress(),
        0.5,
        "the first of two runs is half the series"
    );
    boolean_with_control(&a, &b, shift(0.5), BooleanOp::Union, Some(&second)).unwrap();
    assert_eq!(control.progress(), 1.0, "the last run completes the series");

    let fresh = BooleanControl::new();
    let stage = fresh.stage(1, 3);
    fresh.cancel();
    assert!(
        stage.is_cancelled(),
        "cancelling the series stops every stage"
    );
    let err = boolean_with_control(&a, &b, shift(0.5), BooleanOp::Union, Some(&stage));
    assert_eq!(err.unwrap_err(), MeshError::Cancelled);
}
