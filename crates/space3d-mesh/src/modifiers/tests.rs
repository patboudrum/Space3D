use glam::DVec3;

use super::*;
use crate::halfedge::HalfEdgeMesh;
use crate::primitives;

const EPS: f64 = 1e-9;

fn mirror_x(merge: bool) -> Modifier {
    Modifier::new(ModifierKind::Mirror(MirrorParams {
        axis: Axis::X,
        merge,
        ..MirrorParams::default()
    }))
}

fn array(count: u32, relative: DVec3, constant: DVec3) -> Modifier {
    Modifier::new(ModifierKind::Array(ArrayParams {
        count,
        relative,
        constant,
    }))
}

/// Cube of edge 2 whose faces touch the plane x = 0 (spans x in 0..2).
fn half_cube() -> HalfEdgeMesh {
    let cube = primitives::cube(2.0).unwrap();
    let all: Vec<_> = cube.vertices().collect();
    cube.with_moved_vertices(&all, |p| p + DVec3::X).unwrap()
}

/// Two quads side by side on x in 0..2, in the plane y = 0 (an open mesh touching x = 0).
fn half_strip() -> HalfEdgeMesh {
    let positions = [
        DVec3::new(0.0, 0.0, 0.0),
        DVec3::new(1.0, 0.0, 0.0),
        DVec3::new(2.0, 0.0, 0.0),
        DVec3::new(0.0, 0.0, 1.0),
        DVec3::new(1.0, 0.0, 1.0),
        DVec3::new(2.0, 0.0, 1.0),
    ];
    // Counter-clockwise seen from +Y.
    let faces = [[0, 3, 4, 1], [1, 4, 5, 2]];
    HalfEdgeMesh::from_polygons(&positions, &faces).unwrap()
}

#[test]
fn mirror_welds_a_half_solid_into_one_closed_solid() {
    let out = evaluate(&half_cube(), &[mirror_x(true)]);
    assert!(out.skipped.is_empty());
    let m = &out.mesh;
    m.validate().unwrap();
    assert!(m.is_closed());
    assert_eq!(m.faces().count(), 10, "the two faces in the plane vanish");
    assert_eq!(m.vertex_count(), 12);
    assert!(
        (m.signed_volume() - 16.0).abs() < EPS,
        "{}",
        m.signed_volume()
    );
    assert_eq!(
        m.bounds().unwrap(),
        (DVec3::new(-2.0, -1.0, -1.0), DVec3::new(2.0, 1.0, 1.0))
    );
}

#[test]
fn mirror_without_merge_keeps_two_closed_halves() {
    let out = evaluate(&half_cube(), &[mirror_x(false)]);
    assert!(out.skipped.is_empty());
    out.mesh.validate().unwrap();
    assert_eq!(out.mesh.face_count(), 12);
    assert_eq!(out.mesh.vertex_count(), 16);
    assert!((out.mesh.signed_volume() - 16.0).abs() < EPS);
}

#[test]
fn mirror_of_an_open_strip_joins_along_the_plane() {
    let out = evaluate(&half_strip(), &[mirror_x(true)]);
    assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    let m = &out.mesh;
    m.validate().unwrap();
    assert_eq!(m.face_count(), 4);
    assert_eq!(m.vertex_count(), 10, "the two seam vertices are shared");
    assert!((m.surface_area() - 4.0).abs() < EPS);
    // All four faces still look up (consistent orientation after the reflection).
    for f in m.faces() {
        assert!(m.face_normal(f).y > 0.999, "face {f:?} flipped");
    }
    // Each face remembers the base face it was made from.
    assert_eq!(out.source_faces, vec![0, 1, 0, 1]);
}

#[test]
fn mirror_of_a_mesh_straddling_the_plane_is_refused_when_it_cannot_weld() {
    // A plane crossing x = 0 in its middle: the seam edges would be used by four faces.
    let plane = primitives::plane(4.0, 4.0, 4, 4).unwrap();
    let out = evaluate(&plane, &[mirror_x(true)]);
    assert_eq!(out.skipped.len(), 1);
    assert_eq!(
        out.mesh, plane,
        "a refused modifier leaves the mesh untouched"
    );
    assert_eq!(out.source_faces.len(), plane.face_count());
}

#[test]
fn mirror_that_would_leave_nothing_is_refused() {
    let flat = primitives::plane(2.0, 2.0, 1, 1).unwrap();
    let flat_in_plane = Modifier::new(ModifierKind::Mirror(MirrorParams {
        axis: Axis::Y,
        ..MirrorParams::default()
    }));
    let out = evaluate(&flat, &[flat_in_plane]);
    assert_eq!(out.skipped.len(), 1);
}

#[test]
fn array_repeats_by_relative_and_constant_offsets() {
    let cube = primitives::cube(2.0).unwrap();
    let out = evaluate(&cube, &[array(3, DVec3::X, DVec3::ZERO)]);
    let m = &out.mesh;
    m.validate().unwrap();
    assert_eq!(m.face_count(), 18);
    assert_eq!(m.vertex_count(), 24);
    assert!((m.signed_volume() - 24.0).abs() < EPS);
    assert_eq!(
        m.bounds().unwrap().1.x,
        5.0,
        "copies touch: step = 1 x size 2"
    );
    assert_eq!(out.source_faces[..7], [0, 1, 2, 3, 4, 5, 0]);

    // relative 0.5 x size 2 + constant 1 -> step 2 along Y, and Z by constant only.
    let out = evaluate(
        &cube,
        &[array(
            2,
            DVec3::new(0.0, 0.5, 0.0),
            DVec3::new(0.0, 1.0, 3.0),
        )],
    );
    let (lo, hi) = out.mesh.bounds().unwrap();
    assert_eq!((lo.y, hi.y, hi.z), (-1.0, 3.0, 4.0));
}

#[test]
fn array_of_one_is_the_identity() {
    let cube = primitives::cube(2.0).unwrap();
    let out = evaluate(&cube, &[array(1, DVec3::X, DVec3::ZERO)]);
    assert_eq!(out.mesh.to_polygons(), cube.to_polygons());
    assert_eq!(out.source_faces, (0..6).collect::<Vec<u32>>());
}

#[test]
fn bad_parameters_are_skipped_not_applied() {
    let cube = primitives::cube(2.0).unwrap();
    let bad = [
        array(0, DVec3::X, DVec3::ZERO),
        array(MAX_ARRAY_COUNT + 1, DVec3::X, DVec3::ZERO),
        array(2, DVec3::new(f64::NAN, 0.0, 0.0), DVec3::ZERO),
        array(2, DVec3::ZERO, DVec3::new(0.0, f64::INFINITY, 0.0)),
        array(2, DVec3::splat(f64::MAX), DVec3::ZERO),
        Modifier::new(ModifierKind::Mirror(MirrorParams {
            merge_distance: -1.0,
            ..MirrorParams::default()
        })),
    ];
    for modifier in bad {
        let out = evaluate(&cube, &[modifier]);
        assert_eq!(out.skipped.len(), 1, "{modifier:?}");
        assert_eq!(out.mesh, cube);
    }
}

#[test]
fn too_many_faces_is_refused() {
    let sphere = primitives::uv_sphere(1.0, 32, 16).unwrap();
    let huge = [array(256, DVec3::X, DVec3::ZERO); 3];
    let out = evaluate(&sphere, &huge);
    assert!(!out.skipped.is_empty());
    assert!(out.mesh.face_count() <= MAX_MODIFIED_FACES);
}

#[test]
fn disabled_modifiers_are_ignored_and_the_stack_order_matters() {
    let cube = half_cube();
    let off = Modifier {
        enabled: false,
        ..mirror_x(true)
    };
    let out = evaluate(&cube, &[off]);
    assert_eq!(out.mesh, cube);
    assert!(out.skipped.is_empty());

    let step = array(2, DVec3::new(0.0, 1.0, 0.0), DVec3::ZERO);
    let a = evaluate(&cube, &[mirror_x(true), step]);
    let b = evaluate(&cube, &[step, mirror_x(true)]);
    assert!(a.skipped.is_empty() && b.skipped.is_empty());
    // Mirror then array: one 4-wide solid twice. Array then mirror: the same, built the other way.
    assert_eq!(a.mesh.face_count(), 20);
    assert_eq!(b.mesh.face_count(), 20);
    assert!((a.mesh.signed_volume() - 32.0).abs() < EPS);
    assert_ne!(a.mesh.to_polygons(), b.mesh.to_polygons());
}

#[test]
fn source_faces_are_composed_through_the_stack() {
    let cube = primitives::cube(2.0).unwrap();
    let out = evaluate(
        &cube,
        &[
            mirror_x(false),
            array(2, DVec3::new(0.0, 2.0, 0.0), DVec3::ZERO),
        ],
    );
    assert_eq!(out.mesh.face_count(), 24);
    assert!(out.source_faces.iter().all(|&f| f < 6));
    let expected: Vec<u32> = (0..6).chain(0..6).chain(0..6).chain(0..6).collect();
    assert_eq!(out.source_faces, expected);
}

#[test]
fn evaluation_is_deterministic() {
    let sphere = primitives::uv_sphere(1.0, 16, 8).unwrap();
    let all: Vec<_> = sphere.vertices().collect();
    let sphere = sphere.with_moved_vertices(&all, |p| p + DVec3::X).unwrap();
    let stack = [
        mirror_x(true),
        array(4, DVec3::new(0.0, 0.0, 1.0), DVec3::ZERO),
    ];
    let a = evaluate(&sphere, &stack);
    let b = evaluate(&sphere, &stack);
    assert_eq!(a, b);
    assert_eq!(a.mesh.to_polygons(), b.mesh.to_polygons());
}

#[test]
fn axis_ids_round_trip() {
    for axis in Axis::ALL {
        assert_eq!(Axis::from_id(axis.id()), Some(axis));
    }
    assert_eq!(Axis::from_id("w"), None);
}
