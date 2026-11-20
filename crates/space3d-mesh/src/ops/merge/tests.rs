//! Regrouping of triangles: whole regions, aligned vertices, refusals, determinism.

use glam::DVec3;

use super::{area_vector, concave, merge_coplanar, merge_faces};
use crate::HalfEdgeMesh;
use crate::ops::finish;

fn p(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x, y, z)
}

/// Rebuilds a mesh from the regrouped faces, as the boolean does.
fn build(positions: &[DVec3], faces: &[Vec<u32>]) -> HalfEdgeMesh {
    let mesh = finish(positions.to_vec(), faces).unwrap();
    mesh.validate().unwrap();
    mesh
}

/// Cube of side 2 centred on the origin, triangulated by hand. `extra` vertices (index 8..) are
/// given by the caller; `tris` lists every triangle (outward, counter-clockwise).
fn cube_corners() -> Vec<DVec3> {
    let mut v = Vec::new();
    for z in [-1.0, 1.0] {
        for y in [-1.0, 1.0] {
            for x in [-1.0, 1.0] {
                v.push(p(x, y, z));
            }
        }
    }
    v // index = x + 2 y + 4 z (0 = low, 1 = high)
}

/// The six quads of the cube, outward.
const QUADS: [[u32; 4]; 6] = [
    [0, 2, 3, 1], // z = -1
    [4, 5, 7, 6], // z = +1
    [0, 1, 5, 4], // y = -1
    [2, 6, 7, 3], // y = +1
    [0, 4, 6, 2], // x = -1
    [1, 3, 7, 5], // x = +1
];

fn fan(quad: [u32; 4]) -> [Vec<u32>; 2] {
    [
        vec![quad[0], quad[1], quad[2]],
        vec![quad[0], quad[2], quad[3]],
    ]
}

fn plain_cube_triangles() -> Vec<Vec<u32>> {
    QUADS.into_iter().flat_map(fan).collect()
}

#[test]
fn a_cube_in_triangles_becomes_six_quads() {
    let positions = cube_corners();
    let faces = merge_faces(&positions, &plain_cube_triangles());
    assert_eq!(faces.len(), 6);
    assert!(faces.iter().all(|f| f.len() == 4));
    assert_eq!(build(&positions, &faces).signed_volume(), 8.0);
}

#[test]
fn interior_vertices_of_a_convex_region_vanish() {
    // The +z face as a fan around a centre vertex: the greedy merge cannot close the fan.
    let mut positions = cube_corners();
    positions.push(p(0.0, 0.0, 1.0)); // 8
    let mut tris: Vec<Vec<u32>> = QUADS
        .iter()
        .enumerate()
        .filter(|&(i, _)| i != 1)
        .flat_map(|(_, &q)| fan(q))
        .collect();
    let top = QUADS[1];
    for k in 0..4 {
        tris.push(vec![8, top[k], top[(k + 1) % 4]]);
    }
    let greedy = merge_coplanar(&positions, &tris);
    let merged = merge_faces(&positions, &tris);
    assert_eq!(merged.len(), 6, "greedy kept {} faces", greedy.len());
    let mesh = build(&positions, &merged);
    assert_eq!((mesh.vertex_count(), mesh.face_count()), (8, 6));
    assert_eq!(mesh.signed_volume(), 8.0);
}

#[test]
fn aligned_vertices_shared_by_two_faces_are_removed() {
    // A midpoint on the edge between corners 2 and 3 (y = +1, z = -1), used by the z = -1 and
    // y = +1 faces only.
    let mut positions = cube_corners();
    positions.push(p(0.0, 1.0, -1.0)); // 8
    let mut quads: Vec<Vec<u32>> = QUADS.iter().map(|q| q.to_vec()).collect();
    quads[0] = vec![0, 2, 8, 3, 1];
    quads[3] = vec![6, 7, 3, 8, 2];
    let tris: Vec<Vec<u32>> = quads
        .iter()
        .flat_map(|q| (1..q.len() - 1).map(|i| vec![q[0], q[i], q[i + 1]]))
        .collect();
    let faces = merge_faces(&positions, &tris);
    let mesh = build(&positions, &faces);
    assert_eq!((mesh.vertex_count(), mesh.face_count()), (8, 6));
    assert!(faces.iter().all(|f| f.len() == 4));
}

#[test]
fn a_straight_vertex_shared_by_more_than_two_faces_is_kept() {
    // The back wall of a cube is split at x = 0 into a vertical panel and a tilted one, with a
    // wedge between them. Vertex 8 (0, 1, -1) is straight on the bottom edge, but four faces meet
    // there: dropping it from the bottom would leave a T-junction.
    let mut positions = cube_corners();
    positions[7] = p(1.0, 1.5, 1.0);
    positions.extend([p(0.0, 1.0, -1.0), p(0.0, 1.0, 1.0), p(0.0, 1.5, 1.0)]); // 8, 9, 10
    let tris: Vec<Vec<u32>> = [
        [0, 2, 8],
        [0, 8, 3],
        [0, 3, 1], // bottom
        [4, 5, 9],
        [5, 7, 9],
        [7, 10, 9],
        [4, 9, 6], // top (concave)
        [0, 1, 5],
        [0, 5, 4], // front
        [0, 4, 6],
        [0, 6, 2], // left
        [1, 3, 7],
        [1, 7, 5], // right
        [2, 6, 9],
        [2, 9, 8], // vertical panel
        [8, 10, 7],
        [8, 7, 3],  // tilted panel
        [8, 9, 10], // wedge
    ]
    .iter()
    .map(|t| t.to_vec())
    .collect();
    let faces = merge_faces(&positions, &tris);
    let mesh = build(&positions, &faces);
    assert_eq!(mesh.vertex_count(), 11);
    assert!((mesh.signed_volume() - 8.5).abs() < 1e-12);
}

#[test]
fn a_concave_region_falls_back_on_convex_pieces() {
    // An L-shaped prism: the top and bottom are concave.
    let l = [
        (0.0, 0.0),
        (2.0, 0.0),
        (2.0, 1.0),
        (1.0, 1.0),
        (1.0, 2.0),
        (0.0, 2.0),
    ];
    let n = l.len() as u32;
    let mut positions: Vec<DVec3> = l.iter().map(|&(x, y)| p(x, y, 0.0)).collect();
    positions.extend(l.iter().map(|&(x, y)| p(x, y, 1.0)));
    let mut tris: Vec<Vec<u32>> = Vec::new();
    // Bottom (faces -z) and top (faces +z), triangulated by hand.
    for t in [[0, 2, 1], [0, 3, 2], [0, 5, 4], [0, 4, 3]] {
        tris.push(t.to_vec());
        tris.push(
            vec![t[0] + n, t[1] + n, t[2] + n]
                .into_iter()
                .rev()
                .collect(),
        );
    }
    for i in 0..n {
        let (j, a, b) = ((i + 1) % n, i, i + n);
        tris.push(vec![i, j, j + n]);
        tris.push(vec![a, j + n, b]);
    }
    let faces = merge_faces(&positions, &tris);
    let mesh = build(&positions, &faces);
    assert_eq!(mesh.signed_volume(), 3.0);
    for f in mesh.faces() {
        let ps: Vec<DVec3> = mesh
            .face_vertices(f)
            .iter()
            .map(|&v| mesh.position(v))
            .collect();
        let normal = mesh.face_normal(f);
        for i in 0..ps.len() {
            let (a, b, c) = (ps[i], ps[(i + 1) % ps.len()], ps[(i + 2) % ps.len()]);
            assert!((b - a).cross(c - b).dot(normal) > -1e-9, "concave face");
        }
    }
    // Six wall quads, and two convex pieces for each L (the optimum).
    assert_eq!(faces.len(), 10);
}

#[test]
fn fans_that_break_the_greedy_merge_still_merge_as_a_whole() {
    // A flat convex quad fanned around an interior point with a very wide angle pair: merging two
    // neighbours first would make a concave piece.
    let positions = vec![
        p(-10.0, -1.0, 0.0),
        p(10.0, -1.0, 0.0),
        p(10.0, 1.0, 0.0),
        p(-10.0, 1.0, 0.0),
        p(0.0, 0.0, 0.0),
    ];
    let tris: Vec<Vec<u32>> = (0..4).map(|k| vec![4, k, (k + 1) % 4]).collect();
    let faces = merge_faces(&positions, &tris);
    assert_eq!(faces, vec![vec![0, 1, 2, 3]]);
}

#[test]
fn degenerate_and_tilted_triangles_are_left_alone() {
    // Two triangles sharing an edge, bent by a visible angle: no merge.
    let positions = vec![
        p(0.0, 0.0, 0.0),
        p(1.0, 0.0, 0.0),
        p(1.0, 1.0, 0.0),
        p(0.0, 1.0, 0.5),
    ];
    let faces = merge_faces(&positions, &[vec![0, 1, 2], vec![0, 2, 3]]);
    assert_eq!(faces.len(), 2);
    // A zero-area triangle stays as it is.
    let flat = vec![p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), p(2.0, 0.0, 0.0)];
    assert_eq!(merge_faces(&flat, &[vec![0, 1, 2]]), vec![vec![0, 1, 2]]);
}

#[test]
fn the_result_does_not_depend_on_the_run() {
    let positions = cube_corners();
    let tris = plain_cube_triangles();
    assert_eq!(
        merge_faces(&positions, &tris),
        merge_faces(&positions, &tris)
    );
}

#[test]
fn area_vector_matches_the_triangle_cross_product() {
    let positions = vec![p(5.0, 5.0, 5.0), p(7.0, 5.0, 5.0), p(5.0, 8.0, 5.0)];
    assert_eq!(area_vector(&positions, &[0, 1, 2]), p(0.0, 0.0, 6.0));
    // A quad = two triangles.
    let q = vec![
        p(0.0, 0.0, 0.0),
        p(2.0, 0.0, 0.0),
        p(2.0, 2.0, 0.0),
        p(0.0, 2.0, 0.0),
    ];
    assert_eq!(area_vector(&q, &[0, 1, 2, 3]), p(0.0, 0.0, 8.0));
}

#[test]
fn concave_split_finds_the_best_of_several_starts() {
    // A polygon with two reflex corners (a "C") needs three convex pieces; the result must not
    // depend on which corner the clipping starts from, and must keep every piece convex.
    let c = [
        (0.0, 0.0),
        (3.0, 0.0),
        (3.0, 1.0),
        (1.0, 1.0),
        (1.0, 2.0),
        (3.0, 2.0),
        (3.0, 3.0),
        (0.0, 3.0),
    ];
    let positions: Vec<DVec3> = c.iter().map(|&(x, y)| p(x, y, 0.0)).collect();
    let poly: Vec<u32> = (0..c.len() as u32).collect();
    let pieces = concave::split(&positions, &poly, DVec3::Z).unwrap();
    assert_eq!(pieces.len(), 3);
    let area: f64 = pieces
        .iter()
        .map(|f| area_vector(&positions, f).z / 2.0)
        .sum();
    assert!((area - 7.0).abs() < 1e-12);
    for piece in &pieces {
        let m = piece.len();
        for i in 0..m {
            let q = |k: usize| positions[piece[k % m] as usize];
            let (e1, e2) = (q(i + 1) - q(i), q(i + 2) - q(i + 1));
            assert!(e1.cross(e2).z >= -1e-12, "concave piece");
        }
    }
}

#[test]
fn concave_split_refuses_what_it_cannot_clip() {
    // Too few corners, and a self-touching bow tie that has no ear.
    let positions = vec![
        p(0.0, 0.0, 0.0),
        p(1.0, 0.0, 0.0),
        p(1.0, 1.0, 0.0),
        p(0.0, 1.0, 0.0),
    ];
    assert!(concave::split(&positions, &[0, 1], DVec3::Z).is_none());
    assert!(concave::split(&positions, &[0, 2, 1, 3], DVec3::Z).is_none());
}

#[test]
fn a_region_with_a_hole_keeps_the_greedy_result() {
    // A square frame (outer 4x4, hole 2x2) in 8 triangles: no single loop, so no re-clipping.
    let positions = vec![
        p(0.0, 0.0, 0.0),
        p(4.0, 0.0, 0.0),
        p(4.0, 4.0, 0.0),
        p(0.0, 4.0, 0.0),
        p(1.0, 1.0, 0.0),
        p(3.0, 1.0, 0.0),
        p(3.0, 3.0, 0.0),
        p(1.0, 3.0, 0.0),
    ];
    let mut tris = Vec::new();
    for k in 0..4u32 {
        let l = (k + 1) % 4;
        tris.push(vec![k, l, 4 + l]);
        tris.push(vec![k, 4 + l, 4 + k]);
    }
    let faces = merge_faces(&positions, &tris);
    assert_eq!(faces, merge_coplanar(&positions, &tris));
    assert_eq!(faces.len(), 4, "four trapezoids");
}
