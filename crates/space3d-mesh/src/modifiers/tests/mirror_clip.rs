//! The mirror that clips: what lies beyond the plane is cut, then replaced by the reflection.

use super::*;

fn clipping(side: ClipSide, merge: bool) -> Modifier {
    Modifier::new(ModifierKind::Mirror(MirrorParams {
        clip: side,
        merge,
        ..MirrorParams::default()
    }))
}

/// A cube of edge 2 centred at `x = 0.5`: it spans x in -0.5..1.5, across the plane x = 0.
fn straddling() -> HalfEdgeMesh {
    cube_at(DVec3::new(0.5, 0.0, 0.0))
}

#[test]
fn a_cube_across_the_plane_is_symmetrised_towards_the_kept_side() {
    let out = evaluate(&straddling(), &[clipping(ClipSide::Positive, true)]);
    assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    let m = &out.mesh;
    assert!(m.is_closed(), "the cut vertices weld to their reflection");
    assert_eq!(
        m.faces().count(),
        10,
        "the two halves, nothing in the plane"
    );
    // x in 0..1.5 doubled: 1.5 * 2 * 2 * 2.
    assert!(
        (m.signed_volume() - 12.0).abs() < EPS,
        "{}",
        m.signed_volume()
    );
    let (lo, hi) = m.bounds().unwrap();
    assert!((lo - DVec3::new(-1.5, -1.0, -1.0)).length() < EPS, "{lo}");
    assert!((hi - DVec3::new(1.5, 1.0, 1.0)).length() < EPS, "{hi}");
}

#[test]
fn the_negative_side_keeps_the_other_part() {
    let out = evaluate(&straddling(), &[clipping(ClipSide::Negative, true)]);
    assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    let m = &out.mesh;
    assert!(m.is_closed());
    // x in -0.5..0 doubled: 0.5 * 2 * 2 * 2.
    assert!(
        (m.signed_volume() - 4.0).abs() < EPS,
        "{}",
        m.signed_volume()
    );
    let (lo, hi) = m.bounds().unwrap();
    assert!((lo - DVec3::new(-0.5, -1.0, -1.0)).length() < EPS, "{lo}");
    assert!((hi - DVec3::new(0.5, 1.0, 1.0)).length() < EPS, "{hi}");
}

#[test]
fn off_is_the_plain_mirror() {
    let cube = straddling();
    let plain = evaluate(&cube, &[mirror_x(true)]);
    let off = evaluate(&cube, &[clipping(ClipSide::Off, true)]);
    assert_eq!(plain.mesh, off.mesh);
    assert_eq!(plain.source_faces, off.source_faces);
}

#[test]
fn a_mesh_wholly_on_the_kept_side_is_not_changed_by_the_clip() {
    let cube = half_cube();
    let plain = evaluate(&cube, &[mirror_x(true)]);
    let clipped = evaluate(&cube, &[clipping(ClipSide::Positive, true)]);
    assert_eq!(plain.mesh.faces().count(), clipped.mesh.faces().count());
    assert!((plain.mesh.signed_volume() - clipped.mesh.signed_volume()).abs() < EPS);
    // On the dropped side the same mesh is cut away whole: nothing to mirror.
    let none = evaluate(&cube, &[clipping(ClipSide::Negative, true)]);
    assert_eq!(none.skipped.len(), 1, "no face is left");
    assert_eq!(none.mesh, cube);
}

#[test]
fn an_oblique_plane_clips_too() {
    // The plane x + y = 0 through the centre of a cube of edge 2: the half beyond it is replaced
    // by the reflection of the other half, which is the whole cube again.
    let cube = primitives::cube(2.0).unwrap();
    let modifier = Modifier::new(ModifierKind::Mirror(MirrorParams {
        normal: Some(DVec3::new(1.0, 1.0, 0.0)),
        clip: ClipSide::Positive,
        ..MirrorParams::default()
    }));
    let out = evaluate(&cube, &[modifier]);
    assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    assert!(out.mesh.is_closed());
    assert!(
        (out.mesh.signed_volume() - 8.0).abs() < 1e-6,
        "{}",
        out.mesh.signed_volume()
    );
    let (lo, hi) = out.mesh.bounds().unwrap();
    assert!((lo - DVec3::splat(-1.0)).length() < 1e-9, "{lo}");
    assert!((hi - DVec3::splat(1.0)).length() < 1e-9, "{hi}");
}

#[test]
fn without_merge_the_two_halves_stay_open() {
    let out = evaluate(&straddling(), &[clipping(ClipSide::Positive, false)]);
    assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    assert_eq!(out.mesh.faces().count(), 10);
    assert!(
        !out.mesh.is_closed(),
        "no cap, and nothing welds the cut edges"
    );
}

#[test]
fn faces_remember_the_input_faces_they_come_from() {
    let cube = straddling();
    let (positions, faces) = cube.to_polygons();
    let dropped: Vec<u32> = (0..faces.len() as u32)
        .filter(|&f| {
            faces[f as usize]
                .iter()
                .all(|&v| positions[v as usize].x < 0.0)
        })
        .collect();
    assert_eq!(dropped.len(), 1, "one face lies wholly beyond the plane");
    let out = evaluate(&cube, &[clipping(ClipSide::Positive, true)]);
    assert_eq!(out.source_faces.len(), out.mesh.faces().count());
    assert!(
        !out.source_faces.contains(&dropped[0]),
        "{:?}",
        out.source_faces
    );
    for face in 0..faces.len() as u32 {
        let uses = out.source_faces.iter().filter(|&&s| s == face).count();
        let expected = if face == dropped[0] { 0 } else { 2 };
        assert_eq!(uses, expected, "face {face}: original and reflection");
    }
}

#[test]
fn the_clip_follows_an_offset_plane() {
    // Plane x = 1: the kept part is x in 1..1.5, mirrored to 0.5..1.5.
    let modifier = Modifier::new(ModifierKind::Mirror(MirrorParams {
        offset: 1.0,
        clip: ClipSide::Positive,
        ..MirrorParams::default()
    }));
    let out = evaluate(&straddling(), &[modifier]);
    assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    let (lo, hi) = out.mesh.bounds().unwrap();
    assert!(
        (lo.x - 0.5).abs() < EPS && (hi.x - 1.5).abs() < EPS,
        "{lo} {hi}"
    );
    assert!(out.mesh.is_closed());
}

#[test]
fn clipping_is_deterministic() {
    let a = evaluate(&straddling(), &[clipping(ClipSide::Positive, true)]);
    let b = evaluate(&straddling(), &[clipping(ClipSide::Positive, true)]);
    assert_eq!(a, b);
}

#[test]
fn a_face_within_the_welding_distance_is_not_cut_into_slivers() {
    // The cube's left face lies 0.005 beyond the plane, inside a welding distance of 0.01: it counts
    // as lying in the plane (welded and removed), the side faces are not trimmed 0.005 from it.
    let cube = cube_at(DVec3::new(0.995, 0.0, 0.0));
    let modifier = Modifier::new(ModifierKind::Mirror(MirrorParams {
        clip: ClipSide::Positive,
        merge_distance: 0.01,
        ..MirrorParams::default()
    }));
    let out = evaluate(&cube, &[modifier]);
    assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    assert!(out.mesh.is_closed());
    assert_eq!(out.mesh.faces().count(), 10);
    assert!(
        out.mesh
            .positions()
            .iter()
            .any(|p| (p.x + 0.005).abs() < 1e-12),
        "the vertices beside the plane keep their place"
    );
}
