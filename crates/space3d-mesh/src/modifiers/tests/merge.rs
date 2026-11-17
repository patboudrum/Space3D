//! Merging the copies of an array where they touch.

use super::*;

fn merged(count: u32, constant: DVec3, distance: f64) -> Modifier {
    Modifier::new(ModifierKind::Array(ArrayParams {
        count,
        relative: DVec3::ZERO,
        constant,
        merge: true,
        merge_distance: distance,
        ..ArrayParams::default()
    }))
}

/// A quarter of a square ring (radii 1 and 2, height 1), from angle 0 to 90 degrees, with flat
/// sides; four of them turned by 90 degrees close up.
fn wedge() -> HalfEdgeMesh {
    let ring = |r: f64, z: f64, quarter: bool| {
        let (x, y) = if quarter { (0.0, r) } else { (r, 0.0) };
        DVec3::new(x, y, z)
    };
    let positions = [
        ring(1.0, 0.0, false), // 0 inner, start, bottom
        ring(2.0, 0.0, false), // 1 outer, start, bottom
        ring(2.0, 0.0, true),  // 2 outer, end, bottom
        ring(1.0, 0.0, true),  // 3 inner, end, bottom
        ring(1.0, 1.0, false), // 4..7: the same, on top
        ring(2.0, 1.0, false),
        ring(2.0, 1.0, true),
        ring(1.0, 1.0, true),
    ];
    let faces = vec![
        vec![0, 3, 2, 1], // bottom
        vec![4, 5, 6, 7], // top
        vec![1, 2, 6, 5], // outer
        vec![0, 4, 7, 3], // inner
        vec![0, 1, 5, 4], // start wall
        vec![3, 7, 6, 2], // end wall
    ];
    let wedge = HalfEdgeMesh::from_polygons(&positions, &faces).unwrap();
    assert!(wedge.signed_volume() > 0.0, "outward faces");
    wedge
}

#[test]
fn touching_cubes_become_one_bar() {
    let cube = primitives::cube(2.0).unwrap();
    let out = evaluate(&cube, &[merged(3, DVec3::new(2.0, 0.0, 0.0), 0.001)]);
    assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    let m = &out.mesh;
    m.validate().unwrap();
    assert_eq!(m.face_count(), 14, "18 faces minus the four walls");
    assert_eq!(m.vertex_count(), 16);
    assert!((m.signed_volume() - 24.0).abs() < EPS);
    assert_eq!(out.source_faces.len(), 14);
    assert!(out.source_faces.iter().all(|&f| f < 6));
    // Without merge nothing is welded: the plain array.
    let plain = evaluate(&cube, &[array(3, DVec3::ZERO, DVec3::new(2.0, 0.0, 0.0))]);
    assert_eq!(plain.mesh.face_count(), 18);
}

#[test]
fn the_welding_distance_decides_what_touches() {
    let cube = primitives::cube(2.0).unwrap();
    let gap = DVec3::new(2.0005, 0.0, 0.0);
    assert_eq!(
        evaluate(&cube, &[merged(2, gap, 0.001)]).mesh.face_count(),
        10,
        "a gap under the distance is closed"
    );
    assert_eq!(
        evaluate(&cube, &[merged(2, gap, 0.0001)]).mesh.face_count(),
        12,
        "a gap over the distance stays"
    );
    let apart = evaluate(&cube, &[merged(2, DVec3::new(3.0, 0.0, 0.0), 0.001)]);
    assert_eq!(apart.mesh.face_count(), 12);
}

#[test]
fn the_last_copy_closes_a_ring_on_the_first() {
    let ring = Modifier::new(ModifierKind::Array(ArrayParams {
        count: 4,
        relative: DVec3::ZERO,
        angle: 90.0,
        merge: true,
        ..ArrayParams::default()
    }));
    let out = evaluate(&wedge(), &[ring]);
    assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    let m = &out.mesh;
    m.validate().unwrap();
    assert_eq!(m.face_count(), 16, "4 faces left of each wedge");
    assert_eq!(m.vertex_count(), 16);
    assert!(
        (m.signed_volume() - 6.0).abs() < EPS,
        "{}",
        m.signed_volume()
    );
    // One copy fewer: an open arc, whose two end walls stay.
    let arc = Modifier::new(ModifierKind::Array(ArrayParams {
        count: 3,
        relative: DVec3::ZERO,
        angle: 90.0,
        merge: true,
        ..ArrayParams::default()
    }));
    let out = evaluate(&wedge(), &[arc]);
    assert_eq!(out.mesh.face_count(), 3 * 4 + 2);
    assert!((out.mesh.signed_volume() - 4.5).abs() < EPS);
}

#[test]
fn vertices_of_one_copy_are_never_welded_together() {
    // A tiny cube (edge 0.0005) with a welding distance bigger than itself.
    let tiny = primitives::cube(0.0005).unwrap();
    let out = evaluate(&tiny, &[merged(2, DVec3::new(5.0, 0.0, 0.0), 0.001)]);
    assert!(out.skipped.is_empty());
    assert_eq!(out.mesh.face_count(), 12);
    assert_eq!(out.mesh.vertex_count(), 16);
}

#[test]
fn copies_on_top_of_each_other_are_refused_and_bad_distances_skipped() {
    let cube = primitives::cube(2.0).unwrap();
    // Same faces, same winding: nothing is a wall, and the doubled faces cannot be one mesh.
    let out = evaluate(&cube, &[merged(2, DVec3::ZERO, 0.001)]);
    assert_eq!(out.skipped.len(), 1);
    assert_eq!(out.mesh, cube);
    for distance in [-1.0, f64::NAN, f64::INFINITY] {
        let out = evaluate(&cube, &[merged(2, DVec3::new(2.0, 0.0, 0.0), distance)]);
        assert_eq!(out.skipped.len(), 1, "{distance}");
    }
    // A single copy has nothing to weld.
    let one = evaluate(&cube, &[merged(1, DVec3::ZERO, 0.001)]);
    assert!(one.skipped.is_empty());
    assert_eq!(one.mesh, cube);
}

#[test]
fn merging_is_deterministic_and_composes_in_the_stack() {
    let cube = primitives::cube(2.0).unwrap();
    let stack = [
        merged(3, DVec3::new(2.0, 0.0, 0.0), 0.001),
        array(2, DVec3::new(0.0, 1.0, 0.0), DVec3::ZERO),
    ];
    let (a, b) = (evaluate(&cube, &stack), evaluate(&cube, &stack));
    assert_eq!(a, b);
    assert_eq!(a.mesh.face_count(), 28);
    assert!(a.source_faces.iter().all(|&f| f < 6));
}
