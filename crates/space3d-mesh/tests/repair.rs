//! Repair of face soups that `from_polygons` refuses: winding, fins, pinched vertices, twists.

use glam::DVec3;
use space3d_mesh::{HalfEdgeMesh, primitives, repair_polygons};

fn cube_soup() -> (Vec<DVec3>, Vec<Vec<u32>>) {
    let (positions, faces) = primitives::cube(2.0).unwrap().to_polygons();
    assert_eq!(faces.len(), 6);
    (positions, faces)
}

#[test]
fn valid_input_is_left_alone() {
    let (p, f) = cube_soup();
    let repaired = repair_polygons(&p, &f).unwrap();
    assert!(!repaired.changed());
    // Vertices are renumbered in order of first use, but every face keeps its corners.
    let corners = |m: &HalfEdgeMesh| {
        let (pos, faces) = m.to_polygons();
        faces
            .iter()
            .map(|face| face.iter().map(|&v| pos[v as usize]).collect::<Vec<_>>())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        corners(&repaired.mesh),
        corners(&HalfEdgeMesh::from_polygons(&p, &f).unwrap())
    );
}

#[test]
fn one_face_wound_the_wrong_way_is_flipped_and_the_cube_stays_closed() {
    let (p, mut f) = cube_soup();
    assert!(HalfEdgeMesh::from_polygons(&p, &f).is_ok());
    f[2].reverse();
    assert!(HalfEdgeMesh::from_polygons(&p, &f).is_err());
    let r = repair_polygons(&p, &f).unwrap();
    assert_eq!((r.flipped_faces, r.split_vertices, r.cut_edges), (1, 0, 0));
    assert!(r.mesh.is_closed());
    assert!((r.mesh.signed_volume() - 8.0).abs() < 1e-12);
    r.mesh.validate().unwrap();
}

#[test]
fn a_cube_inside_out_is_turned_outwards() {
    let (p, f) = cube_soup();
    let inside_out: Vec<Vec<u32>> = f
        .iter()
        .map(|face| face.iter().rev().copied().collect())
        .collect();
    // Consistent, so `from_polygons` accepts it: the repair is only asked for what fails, but
    // it must still orient a closed piece when other faces force a repair.
    assert!(
        HalfEdgeMesh::from_polygons(&p, &inside_out)
            .unwrap()
            .signed_volume()
            < 0.0
    );
    let mut mixed = inside_out;
    // The face the repair starts from is inside out: only the volume tells the right side.
    mixed[5].reverse();
    let r = repair_polygons(&p, &mixed).unwrap();
    assert!(r.mesh.is_closed());
    assert!(r.mesh.signed_volume() > 0.0, "faces must point outward");
    assert_eq!(
        r.flipped_faces, 5,
        "face 0 keeps its winding, 5 others turn"
    );
}

#[test]
fn a_fin_on_an_edge_is_cut_loose_and_the_cube_stays_joined() {
    let (mut p, mut f) = cube_soup();
    let (a, b) = (f[0][0], f[0][1]);
    p.push(DVec3::new(10.0, 10.0, 10.0));
    f.push(vec![a, b, p.len() as u32 - 1]);
    assert!(HalfEdgeMesh::from_polygons(&p, &f).is_err());
    let r = repair_polygons(&p, &f).unwrap();
    assert_eq!(r.mesh.face_count(), 7);
    assert_eq!(r.cut_edges, 1);
    assert_eq!(
        r.split_vertices, 2,
        "the fin gets its own copy of the edge ends"
    );
    assert_eq!(r.mesh.vertex_count(), 11);
    assert_eq!(r.mesh.component_count(), 2);
    r.mesh.validate().unwrap();
}

#[test]
fn a_pinched_vertex_is_split() {
    let p = [DVec3::ZERO, DVec3::X, DVec3::Y, DVec3::NEG_X, DVec3::NEG_Y];
    let f = vec![vec![0, 1, 2], vec![0, 3, 4]];
    assert!(HalfEdgeMesh::from_polygons(&p, &f).is_err());
    let r = repair_polygons(&p, &f).unwrap();
    assert_eq!((r.mesh.vertex_count(), r.split_vertices), (6, 1));
    assert_eq!(r.mesh.component_count(), 2);
}

#[test]
fn unused_positions_are_dropped_without_counting_as_a_repair() {
    let p = [DVec3::ZERO, DVec3::X, DVec3::Y, DVec3::Z];
    let r = repair_polygons(&p, &[vec![0, 1, 2]]).unwrap();
    assert_eq!(r.mesh.vertex_count(), 3);
    assert!(!r.changed());
}

#[test]
fn a_twisted_strip_gives_up_one_join_or_is_refused_cleanly() {
    // The 5-vertex Möbius band: cannot be wound consistently.
    let p: Vec<DVec3> = (0..5)
        .map(|i| {
            let t = f64::from(i) * std::f64::consts::TAU / 5.0;
            DVec3::new(t.cos(), t.sin(), f64::from(i % 2))
        })
        .collect();
    let f: Vec<Vec<u32>> = (0..5).map(|i| vec![i, (i + 1) % 5, (i + 2) % 5]).collect();
    match repair_polygons(&p, &f) {
        Ok(r) => {
            assert!(r.cut_edges >= 1);
            r.mesh.validate().unwrap();
        }
        Err(e) => assert!(e.to_string().contains("edge"), "{e}"),
    }
}

#[test]
fn malformed_faces_are_errors_not_panics() {
    let p = [DVec3::ZERO, DVec3::X, DVec3::Y];
    assert!(repair_polygons(&p, &[vec![0, 1]]).is_err());
    assert!(repair_polygons(&p, &[vec![0, 1, 7]]).is_err());
    assert!(repair_polygons(&p, &[vec![0, 1, 1]]).is_err());
}

#[test]
fn the_result_does_not_depend_on_hash_order() {
    let (mut p, mut f) = cube_soup();
    p.push(DVec3::new(5.0, 5.0, 5.0));
    f.push(vec![f[0][0], f[0][1], p.len() as u32 - 1]);
    f[3].reverse();
    let first = repair_polygons(&p, &f).unwrap().mesh;
    for _ in 0..10 {
        assert_eq!(repair_polygons(&p, &f).unwrap().mesh, first);
    }
}
