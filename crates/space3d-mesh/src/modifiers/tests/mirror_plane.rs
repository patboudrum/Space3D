//! A mirror plane that is not perpendicular to an axis (a free normal).

use super::mirror_offset::mirror_at;
use super::*;

fn free(normal: DVec3, offset: f64, merge: bool) -> Modifier {
    Modifier::new(ModifierKind::Mirror(MirrorParams {
        normal: Some(normal),
        offset,
        merge,
        ..MirrorParams::default()
    }))
}

/// The cube of edge 2 turned by `angle` about Z, so one face is perpendicular to
/// `(cos, sin, 0)` at distance 1 from the origin.
fn turned_cube(angle: f64) -> HalfEdgeMesh {
    let (positions, faces) = primitives::cube(2.0).unwrap().to_polygons();
    let turn = glam::DQuat::from_rotation_z(angle);
    let moved: Vec<DVec3> = positions.iter().map(|&p| turn * p).collect();
    HalfEdgeMesh::from_polygons(&moved, &faces).unwrap()
}

#[test]
fn a_diagonal_plane_swaps_x_and_y() {
    // Reflecting through the plane x = y (normal (1, -1, 0), deliberately not unit).
    let cube = cube_at(DVec3::new(4.0, 0.0, 0.0));
    let out = evaluate(&cube, &[free(DVec3::new(1.0, -1.0, 0.0), 0.0, false)]);
    assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    let m = &out.mesh;
    assert!(m.is_closed());
    assert_eq!(m.faces().count(), 12);
    assert!(
        (m.signed_volume() - 16.0).abs() < EPS,
        "two solids, none inside out: {}",
        m.signed_volume()
    );
    let (lo, hi) = m.bounds().unwrap();
    assert!((lo - DVec3::new(-1.0, -1.0, -1.0)).length() < EPS, "{lo}");
    assert!((hi - DVec3::new(5.0, 5.0, 1.0)).length() < EPS, "{hi}");
}

#[test]
fn the_length_of_the_normal_does_not_matter() {
    let cube = cube_at(DVec3::new(5.0, 1.0, 0.0));
    let unit = evaluate(&cube, &[free(DVec3::X, 3.0, false)]);
    let long = evaluate(&cube, &[free(DVec3::new(250.0, 0.0, 0.0), 3.0, false)]);
    assert_eq!(unit.mesh.to_polygons().0, long.mesh.to_polygons().0);
    let axis = evaluate(&cube, &[mirror_at(Axis::X, 3.0, false)]);
    let (a, b) = (axis.mesh.bounds().unwrap(), unit.mesh.bounds().unwrap());
    assert!((a.0 - b.0).length() < EPS && (a.1 - b.1).length() < EPS);
}

#[test]
fn a_cube_resting_on_a_tilted_plane_becomes_one_solid() {
    // The face of the turned cube facing (cos, sin, 0) lies in the plane at distance 1.
    let angle = 0.6_f64;
    let normal = DVec3::new(angle.cos(), angle.sin(), 0.0);
    let out = evaluate(&turned_cube(angle), &[free(normal, 1.0, true)]);
    assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    let m = &out.mesh;
    assert!(m.is_closed());
    assert_eq!(m.faces().count(), 10, "the two faces in the plane vanish");
    assert!((m.signed_volume() - 16.0).abs() < 1e-6);
}

#[test]
fn the_offset_is_the_distance_along_the_normal_and_decides_the_welding() {
    let angle = 0.6_f64;
    let normal = DVec3::new(angle.cos(), angle.sin(), 0.0);
    // 1.2 is not where the face is: nothing welds, two separate cubes.
    let out = evaluate(&turned_cube(angle), &[free(normal, 1.2, true)]);
    assert_eq!(out.mesh.faces().count(), 12);
    assert!((out.mesh.signed_volume() - 16.0).abs() < 1e-6);
}

#[test]
fn a_free_normal_must_give_a_direction() {
    for bad in [
        DVec3::ZERO,
        DVec3::splat(1e-12),
        DVec3::new(f64::NAN, 0.0, 1.0),
        DVec3::new(f64::INFINITY, 0.0, 0.0),
    ] {
        assert!(free(bad, 0.0, true).check().is_err(), "{bad}");
    }
    assert!(free(DVec3::new(0.0, 0.0, -5.0), 0.0, true).check().is_ok());
}

#[test]
fn an_axis_aligned_plane_is_unchanged_by_the_new_field() {
    let cube = cube_at(DVec3::new(5.0, 0.0, 0.0));
    let by_axis = evaluate(&cube, &[mirror_at(Axis::Z, 0.5, true)]);
    assert!(MirrorParams::default().normal.is_none());
    let (lo, hi) = by_axis.mesh.bounds().unwrap();
    assert_eq!((lo.z, hi.z), (-1.0, 2.0), "z reflected around 0.5");
}
