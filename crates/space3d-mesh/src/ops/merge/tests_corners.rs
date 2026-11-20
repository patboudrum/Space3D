//! Corner cases of the regrouping: ear clipping, convexity, aligned vertices, folds.

use glam::DVec3;

use super::{area_vector, concave, merge_faces, regions, straight};

fn p(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x, y, z)
}

/// A star-shaped heptagon with three reflex corners.
fn star() -> (Vec<DVec3>, Vec<u32>) {
    let pts = [
        (8.0, 0.0),
        (10.0, 13.0),
        (-2.0, 8.0),
        (-14.0, 7.0),
        (-7.0, -3.0),
        (-4.0, -16.0),
        (5.0, -6.0),
    ];
    let positions = pts.iter().map(|&(x, y)| p(x, y, 0.0)).collect();
    (positions, (0..pts.len() as u32).collect())
}

#[test]
fn the_best_starting_corner_is_kept() {
    let (positions, poly) = star();
    let first = concave::pieces_from(&positions, &poly, DVec3::Z, 0).unwrap();
    let best = concave::split(&positions, &poly, DVec3::Z).unwrap();
    // Starting at corner 0 needs three convex pieces, another start only two.
    assert_eq!((first.len(), best.len()), (3, 2));
}

#[test]
fn ears_never_contain_another_corner() {
    // The "C": the corner at (0, 0) has a convex tip whose triangle holds the reflex corner (1, 1).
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
    for start in 0..c.len() {
        let mut ring = poly.clone();
        ring.rotate_left(start);
        let triangles = concave::clip_ears(&positions, &ring, DVec3::Z).unwrap();
        assert_eq!(triangles.len(), c.len() - 2);
        let mut total = 0.0;
        for t in &triangles {
            let area = area_vector(&positions, t).z / 2.0;
            assert!(area > 0.0, "flipped or flat triangle {t:?}");
            total += area;
            for &v in poly.iter().filter(|v| !t.contains(v)) {
                let q = positions[v as usize];
                let inside = (0..3).all(|k| {
                    let (a, b) = (positions[t[k] as usize], positions[t[(k + 1) % 3] as usize]);
                    (b - a).cross(q - a).z > 1e-12
                });
                assert!(!inside, "corner {v} inside {t:?}");
            }
        }
        assert!((total - 7.0).abs() < 1e-12);
    }
}

#[test]
fn a_back_and_forth_corner_is_not_convex() {
    let positions = vec![
        p(0.0, 0.0, 0.0),
        p(2.0, 0.0, 0.0),
        p(1.0, 0.0, 0.0),
        p(1.0, 1.0, 0.0),
    ];
    assert!(!regions::is_convex(&positions, &[0, 1, 2, 3], DVec3::Z));
    // Every corner is flat or a reversal here: only the reversal tells it from a straight line.
    assert!(!regions::is_convex(&positions, &[0, 1, 2], DVec3::Z));
    assert!(regions::is_convex(&positions, &[0, 1, 3], DVec3::Z));
    // Straight corners are accepted.
    let straight_edge = vec![
        p(0.0, 0.0, 0.0),
        p(1.0, 0.0, 0.0),
        p(2.0, 0.0, 0.0),
        p(1.0, 1.0, 0.0),
    ];
    assert!(regions::is_convex(&straight_edge, &[0, 1, 2, 3], DVec3::Z));
}

#[test]
fn a_folded_back_triangle_is_not_merged() {
    // The second triangle lies on top of the first one, facing the other way.
    let positions = vec![
        p(0.0, 0.0, 0.0),
        p(1.0, 0.0, 0.0),
        p(0.0, 1.0, 0.0),
        p(0.2, 0.2, 0.0),
    ];
    let faces = merge_faces(&positions, &[vec![0, 1, 2], vec![2, 1, 3]]);
    assert_eq!(faces.len(), 2);
}

#[test]
fn aligned_corners_are_removed_only_where_two_faces_walk_the_same_edges() {
    let line = |x: f64| p(x, 0.0, 0.0);
    let mut positions = vec![line(0.0), line(1.0), line(2.0)];
    positions.extend([
        p(2.0, 1.0, 0.0),
        p(2.0, -1.0, 0.0),
        p(0.0, 1.0, 0.0),
        p(0.0, -1.0, 0.0),
    ]);
    // Vertex 1 sits between 0 and 2, in faces [0 1 2 3 5] and [2 1 0 6 4]: dropped.
    let mut faces = vec![vec![0, 1, 2, 3, 5], vec![2, 1, 0, 6, 4]];
    straight::remove_aligned(&positions, &mut faces);
    assert_eq!(faces, vec![vec![0, 2, 3, 5], vec![2, 0, 6, 4]]);
    // Two faces that only touch at vertex 1 (a pinch) keep it.
    let mut pinch = vec![vec![0, 1, 2, 3], vec![4, 1, 5, 6]];
    straight::remove_aligned(&positions, &mut pinch);
    assert_eq!(pinch, vec![vec![0, 1, 2, 3], vec![4, 1, 5, 6]]);
    // A reversal (2 is not beyond 1 when seen from 0) is not a straight corner.
    let back = vec![
        line(0.0),
        line(2.0),
        line(1.0),
        p(1.0, 1.0, 0.0),
        p(1.0, -1.0, 0.0),
    ];
    let mut spike = vec![vec![0, 1, 2, 3], vec![2, 1, 0, 4]];
    straight::remove_aligned(&back, &mut spike);
    assert_eq!(spike, vec![vec![0, 1, 2, 3], vec![2, 1, 0, 4]]);
    // A face that would shrink below three corners is left alone.
    let mut flat = vec![vec![0, 1, 2], vec![2, 1, 0, 6]];
    straight::remove_aligned(&positions, &mut flat);
    assert_eq!(flat, vec![vec![0, 1, 2], vec![2, 1, 0, 6]]);
}
