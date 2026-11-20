//! The boolean modifier: the stack combined with another object's mesh.

use glam::DMat4;

use super::*;
use crate::BooleanOp;

fn modifier(op: BooleanOp) -> Modifier {
    Modifier::new(ModifierKind::Boolean(BooleanParams { op, tool: 7 }))
}

fn volume(mesh: &HalfEdgeMesh) -> f64 {
    mesh.signed_volume()
}

#[test]
fn difference_with_a_tool_cuts_the_mesh() {
    let base = primitives::cube(2.0).unwrap();
    let tool = primitives::cube(2.0).unwrap();
    let to_target = DMat4::from_translation(DVec3::new(1.0, 0.0, 0.0));
    let found = |id: u64| {
        (id == 7).then_some(Tool {
            mesh: &tool,
            to_target,
        })
    };
    let out = evaluate_with(&base, &[modifier(BooleanOp::Difference)], &found);
    assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    // Half of the cube is gone: 8 - 4.
    assert!(
        (volume(&out.mesh) - 4.0).abs() < 1e-9,
        "{}",
        volume(&out.mesh)
    );
}

#[test]
fn every_operation_gives_its_volume() {
    let base = primitives::cube(2.0).unwrap();
    let tool = primitives::cube(2.0).unwrap();
    let to_target = DMat4::from_translation(DVec3::new(1.0, 0.0, 0.0));
    let found = |_: u64| {
        Some(Tool {
            mesh: &tool,
            to_target,
        })
    };
    for (op, expected) in [
        (BooleanOp::Union, 12.0),
        (BooleanOp::Difference, 4.0),
        (BooleanOp::Intersection, 4.0),
    ] {
        let out = evaluate_with(&base, &[modifier(op)], &found);
        assert!(out.skipped.is_empty(), "{op:?}: {:?}", out.skipped);
        assert!((volume(&out.mesh) - expected).abs() < 1e-9, "{op:?}");
    }
}

#[test]
fn result_faces_have_no_source_face() {
    let base = primitives::cube(2.0).unwrap();
    let tool = primitives::cube(1.0).unwrap();
    let found = |_: u64| {
        Some(Tool {
            mesh: &tool,
            to_target: DMat4::from_translation(DVec3::new(1.0, 1.0, 1.0)),
        })
    };
    let out = evaluate_with(&base, &[modifier(BooleanOp::Difference)], &found);
    assert_eq!(out.source_faces.len(), out.mesh.face_count());
    assert!(out.source_faces.iter().all(|&f| f == NO_SOURCE_FACE));
}

#[test]
fn a_modifier_after_the_boolean_keeps_the_missing_source() {
    let base = primitives::cube(2.0).unwrap();
    let tool = primitives::cube(1.0).unwrap();
    let found = |_: u64| {
        Some(Tool {
            mesh: &tool,
            to_target: DMat4::from_translation(DVec3::new(1.0, 1.0, 1.0)),
        })
    };
    let out = evaluate_with(
        &base,
        &[
            modifier(BooleanOp::Difference),
            array(2, DVec3::X, DVec3::ZERO),
        ],
        &found,
    );
    assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    assert!(out.source_faces.iter().all(|&f| f == NO_SOURCE_FACE));
}

#[test]
fn a_boolean_after_a_mirror_sees_the_mirrored_mesh() {
    let base = half_cube();
    let tool = primitives::cube(1.0).unwrap();
    let found = |_: u64| {
        Some(Tool {
            mesh: &tool,
            to_target: DMat4::IDENTITY,
        })
    };
    let out = evaluate_with(
        &base,
        &[mirror_x(true), modifier(BooleanOp::Difference)],
        &found,
    );
    assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    // Mirrored cube: 4 x 2 x 2 = 16, minus the unit cube at the centre.
    assert!(
        (volume(&out.mesh) - 15.0).abs() < 1e-9,
        "{}",
        volume(&out.mesh)
    );
}

#[test]
fn a_missing_tool_is_skipped_and_the_mesh_kept() {
    let base = primitives::cube(2.0).unwrap();
    for out in [
        evaluate(&base, &[modifier(BooleanOp::Union)]),
        evaluate_with(&base, &[modifier(BooleanOp::Union)], &|_| None),
    ] {
        assert_eq!(out.skipped.len(), 1);
        assert_eq!(out.skipped[0].0, 0);
        assert_eq!(out.mesh, base);
        assert_eq!(out.source_faces, (0..6).collect::<Vec<u32>>());
    }
}

#[test]
fn a_disabled_boolean_does_nothing() {
    let base = primitives::cube(2.0).unwrap();
    let tool = primitives::cube(2.0).unwrap();
    let found = |_: u64| {
        Some(Tool {
            mesh: &tool,
            to_target: DMat4::IDENTITY,
        })
    };
    let mut m = modifier(BooleanOp::Union);
    m.enabled = false;
    let out = evaluate_with(&base, &[m], &found);
    assert_eq!(out.mesh, base);
    assert!(out.skipped.is_empty());
}

#[test]
fn an_empty_result_is_skipped_with_a_reason() {
    let base = primitives::cube(2.0).unwrap();
    let tool = base.clone();
    let found = |_: u64| {
        Some(Tool {
            mesh: &tool,
            to_target: DMat4::IDENTITY,
        })
    };
    let out = evaluate_with(&base, &[modifier(BooleanOp::Difference)], &found);
    assert_eq!(out.skipped.len(), 1);
    assert_eq!(out.mesh, base);
}

#[test]
fn the_tool_is_looked_up_by_the_id_of_the_modifier() {
    let base = primitives::cube(2.0).unwrap();
    let tool = primitives::cube(2.0).unwrap();
    let asked = std::cell::Cell::new(None);
    let found = |id: u64| {
        asked.set(Some(id));
        None::<Tool<'_>>
    };
    let _ = evaluate_with(&base, &[modifier(BooleanOp::Union)], &found);
    assert_eq!(asked.get(), Some(7));
    assert_eq!(modifier(BooleanOp::Union).tool(), Some(7));
    assert_eq!(mirror_x(true).tool(), None);
    drop(tool);
}

#[test]
fn evaluation_is_deterministic() {
    let base = primitives::cube(2.0).unwrap();
    let tool = primitives::cube(1.5).unwrap();
    let to_target = DMat4::from_translation(DVec3::new(0.7, 0.4, 0.2));
    let found = |_: u64| {
        Some(Tool {
            mesh: &tool,
            to_target,
        })
    };
    let stack = [modifier(BooleanOp::Union)];
    assert_eq!(
        evaluate_with(&base, &stack, &found),
        evaluate_with(&base, &stack, &found)
    );
}

#[test]
fn a_controlled_run_matches_the_plain_one_and_can_be_cancelled() {
    let base = primitives::cube(2.0).unwrap();
    let tool = primitives::cube(2.0).unwrap();
    let to_target = DMat4::from_translation(DVec3::new(1.0, 0.0, 0.0));
    let found = |id: u64| {
        (id == 7).then_some(Tool {
            mesh: &tool,
            to_target,
        })
    };
    let stack = [modifier(BooleanOp::Difference)];
    let control = BooleanControl::new();
    let controlled = evaluate_controlled(&base, &stack, &found, Some(&control)).unwrap();
    assert_eq!(controlled, evaluate_with(&base, &stack, &found));
    assert!(control.progress() > 0.99, "{}", control.progress());
    // A stopped run fails as a whole instead of skipping the boolean.
    let stopped = BooleanControl::new();
    stopped.cancel();
    assert_eq!(
        evaluate_controlled(&base, &stack, &found, Some(&stopped)),
        Err(MeshError::Cancelled)
    );
}
