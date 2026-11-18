//! A mirror plane that does not pass through the origin.

use super::*;

pub(super) fn mirror_at(axis: Axis, offset: f64, merge: bool) -> Modifier {
    Modifier::new(ModifierKind::Mirror(MirrorParams {
        axis,
        offset,
        merge,
        ..MirrorParams::default()
    }))
}

#[test]
fn a_cube_resting_on_an_offset_plane_becomes_one_solid() {
    // The cube spans x in 3..5 and its left face lies in the plane x = 3.
    let cube = cube_at(DVec3::new(4.0, 0.0, 0.0));
    let out = evaluate(&cube, &[mirror_at(Axis::X, 3.0, true)]);
    assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    let m = &out.mesh;
    assert!(m.is_closed());
    assert_eq!(m.faces().count(), 10, "the two faces in the plane vanish");
    assert!((m.signed_volume() - 16.0).abs() < EPS);
    assert_eq!(
        m.bounds().unwrap(),
        (DVec3::new(1.0, -1.0, -1.0), DVec3::new(5.0, 1.0, 1.0))
    );
}

#[test]
fn the_reflection_is_around_the_plane_not_the_origin() {
    // Without welding, a cube at x = 5 reflects to x = 1 around x = 3 (and to -5 around 0).
    let cube = cube_at(DVec3::new(5.0, 0.0, 0.0));
    let out = evaluate(&cube, &[mirror_at(Axis::X, 3.0, false)]);
    assert!(out.skipped.is_empty());
    let (lo, hi) = out.mesh.bounds().unwrap();
    assert_eq!((lo.x, hi.x), (0.0, 6.0), "copies at x 4..6 and 0..2");
    let centre_of_copy = |range: std::ops::Range<usize>| {
        let (positions, faces) = out.mesh.to_polygons();
        let used: Vec<DVec3> = faces[range]
            .iter()
            .flatten()
            .map(|&v| positions[v as usize])
            .collect();
        used.iter().sum::<DVec3>() / used.len() as f64
    };
    assert!((centre_of_copy(6..12).x - 1.0).abs() < EPS);
}

#[test]
fn the_plane_can_be_on_any_axis_and_on_the_negative_side() {
    let cube = cube_at(DVec3::new(0.0, -4.0, 0.0));
    let out = evaluate(&cube, &[mirror_at(Axis::Y, -3.0, true)]);
    assert!(out.skipped.is_empty());
    assert!(out.mesh.is_closed());
    assert_eq!(
        out.mesh.bounds().unwrap(),
        (DVec3::new(-1.0, -5.0, -1.0), DVec3::new(1.0, -1.0, 1.0))
    );
}

#[test]
fn the_offset_decides_which_vertices_weld() {
    // The half cube touches x = 0, not x = 0.5: nothing welds around the latter.
    let welded = evaluate(&half_cube(), &[mirror_at(Axis::X, 0.0, true)]);
    let apart = evaluate(&half_cube(), &[mirror_at(Axis::X, 0.5, true)]);
    assert_eq!(welded.mesh.faces().count(), 10);
    assert_eq!(apart.mesh.faces().count(), 12, "two separate cubes");
    assert_eq!(apart.mesh.vertex_count(), 16);
    assert_eq!(
        apart.mesh.bounds().unwrap(),
        (DVec3::new(-1.0, -1.0, -1.0), DVec3::new(2.0, 1.0, 1.0))
    );
}

#[test]
fn a_zero_offset_is_the_plane_through_the_origin() {
    let at_origin = evaluate(&half_cube(), &[mirror_x(true)]);
    let explicit = evaluate(&half_cube(), &[mirror_at(Axis::X, 0.0, true)]);
    assert_eq!(at_origin, explicit);
    assert_eq!(MirrorParams::default().offset, 0.0);
}

#[test]
fn a_bad_offset_is_skipped() {
    for offset in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let out = evaluate(&half_cube(), &[mirror_at(Axis::X, offset, true)]);
        assert!(
            mirror_at(Axis::X, offset, true).check().is_err(),
            "{offset}"
        );
        assert_eq!(out.skipped.len(), 1, "{offset}");
        assert_eq!(out.mesh, half_cube());
    }
}
