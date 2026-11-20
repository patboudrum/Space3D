//! Regions with holes: bridges from the holes to the outline (ADR-0155).

use glam::{DVec2, DVec3};

use super::bridge::{inside_angle, meet, turn};
use super::{area_vector, bridge, merge_coplanar, merge_faces, regions::is_convex};
use crate::ops::finish;

/// A `w` x `h` grid of unit cells, each cut in two triangles, minus the cells in `missing`.
/// Grid vertex (x, y) has index `y * (w + 1) + x`.
fn grid(w: u32, h: u32, missing: &[(u32, u32)]) -> (Vec<DVec3>, Vec<Vec<u32>>) {
    let positions = (0..=h)
        .flat_map(|y| (0..=w).map(move |x| DVec3::new(x as f64, y as f64, 0.0)))
        .collect();
    let id = |x: u32, y: u32| y * (w + 1) + x;
    let mut tris = Vec::new();
    for y in 0..h {
        for x in (0..w).filter(|&x| !missing.contains(&(x, y))) {
            let (a, b, c, d) = (id(x, y), id(x + 1, y), id(x + 1, y + 1), id(x, y + 1));
            tris.push(vec![a, b, c]);
            tris.push(vec![a, c, d]);
        }
    }
    (positions, tris)
}

fn total_area(positions: &[DVec3], faces: &[Vec<u32>]) -> f64 {
    faces
        .iter()
        .map(|f| area_vector(positions, f).z / 2.0)
        .sum()
}

/// The regrouping keeps the surface, gives convex faces and a mesh the half-edge structure takes.
fn merged(positions: &[DVec3], tris: &[Vec<u32>]) -> Vec<Vec<u32>> {
    let faces = merge_faces(positions, tris);
    assert!((total_area(positions, &faces) - total_area(positions, tris)).abs() < 1e-9);
    for f in &faces {
        assert!(is_convex(positions, f, DVec3::Z), "{f:?} is not convex");
    }
    finish(positions.to_vec(), &faces)
        .unwrap()
        .validate()
        .unwrap();
    faces
}

#[test]
fn a_frame_is_cut_into_convex_pieces() {
    let (positions, tris) = grid(4, 4, &[(1, 1), (2, 1), (1, 2), (2, 2)]);
    let faces = merged(&positions, &tris);
    assert_eq!(faces.len(), 4, "four rectangles around the hole");
}

#[test]
fn bridges_beat_the_greedy_merge_around_holes() {
    // Cells removed: a 1 x 1 hole in the middle of a 5 x 5 square, and two holes in a 7 x 3 bar.
    for (w, h, missing) in [
        (5, 5, vec![(2, 2)]),
        (7, 3, vec![(2, 1), (4, 1)]),
        (6, 6, vec![(2, 2), (3, 2), (2, 3)]),
    ] {
        let (positions, tris) = grid(w, h, &missing);
        let faces = merged(&positions, &tris);
        let greedy = merge_coplanar(&positions, &tris);
        assert!(faces.len() <= greedy.len(), "{missing:?}");
    }
    let (positions, tris) = grid(5, 5, &[(2, 2)]);
    assert!(merged(&positions, &tris).len() < merge_coplanar(&positions, &tris).len());
}

#[test]
fn a_hole_touching_the_outline_is_left_to_the_greedy_merge() {
    // The hole (1, 1) meets the notch (0, 0) at a single vertex: the boundary pinches there.
    let (positions, tris) = grid(3, 3, &[(1, 1), (0, 0)]);
    let faces = merge_faces(&positions, &tris);
    assert_eq!(faces.len(), merge_coplanar(&positions, &tris).len());
    assert!((total_area(&positions, &faces) - 7.0).abs() < 1e-9);
}

#[test]
fn bridging_is_deterministic() {
    let (positions, tris) = grid(7, 3, &[(2, 1), (4, 1)]);
    assert_eq!(
        merge_faces(&positions, &tris),
        merge_faces(&positions, &tris)
    );
}

#[test]
fn a_bridge_joins_each_hole_and_covers_the_region() {
    // Outer square 0..4 (ids 0..4), hole 1..3 clockwise (ids 4..8).
    let pts = [
        (0, 0),
        (4, 0),
        (4, 4),
        (0, 4),
        (1, 1),
        (1, 3),
        (3, 3),
        (3, 1),
    ];
    let positions: Vec<DVec3> = pts
        .iter()
        .map(|&(x, y)| DVec3::new(x as f64, y as f64, 0.0))
        .collect();
    let pieces = bridge::split(&positions, &[0, 1, 2, 3], &[vec![4, 5, 6, 7]], DVec3::Z).unwrap();
    assert!((total_area(&positions, &pieces) - 12.0).abs() < 1e-9);
    assert!(pieces.iter().all(|f| is_convex(&positions, f, DVec3::Z)));
    // Every hole corner is used by a piece: the hole stays a hole.
    for v in 4..8 {
        assert!(pieces.iter().any(|f| f.contains(&v)));
    }
}

#[test]
fn a_region_too_large_to_clip_is_refused() {
    // 150 + 100 corners are over the 200 limit of the clipping.
    let ring = |n: u32, r: f64, sign: f64, base: u32| -> (Vec<DVec3>, Vec<u32>) {
        let pts = (0..n)
            .map(|i| {
                let a = sign * std::f64::consts::TAU * i as f64 / n as f64;
                DVec3::new(r * a.cos(), r * a.sin(), 0.0)
            })
            .collect();
        (pts, (base..base + n).collect())
    };
    let (mut positions, outer) = ring(150, 10.0, 1.0, 0);
    let (inner, hole) = ring(100, 3.0, -1.0, 150);
    positions.extend(inner);
    assert!(bridge::split(&positions, &outer, &[hole], DVec3::Z).is_none());
}

/// Independent oracle: sampled points are inside exactly one piece when they are inside the
/// region (outline minus holes, even-odd rule) and in none otherwise.
fn assert_covers_exactly(positions: &[DVec3], loops: &[&[u32]], pieces: &[Vec<u32>]) {
    let inside = |poly: &[u32], x: f64, y: f64| {
        let mut odd = false;
        for i in 0..poly.len() {
            let (a, b) = (
                positions[poly[i] as usize],
                positions[poly[(i + 1) % poly.len()] as usize],
            );
            if (a.y > y) != (b.y > y) && x < a.x + (y - a.y) * (b.x - a.x) / (b.y - a.y) {
                odd = !odd;
            }
        }
        odd
    };
    let (lo, hi) = (
        positions
            .iter()
            .fold(DVec3::splat(f64::MAX), |m, &p| m.min(p)),
        positions
            .iter()
            .fold(DVec3::splat(f64::MIN), |m, &p| m.max(p)),
    );
    let steps = 90;
    for i in 0..steps {
        for j in 0..steps {
            // Irrational offsets keep the samples off every edge of the integer test shapes.
            let x = lo.x + (hi.x - lo.x) * (i as f64 + 0.3141) / steps as f64;
            let y = lo.y + (hi.y - lo.y) * (j as f64 + 0.2718) / steps as f64;
            let in_region = loops.iter().filter(|l| inside(l, x, y)).count() % 2 == 1;
            let covering = pieces.iter().filter(|p| inside(p, x, y)).count();
            assert_eq!(covering, usize::from(in_region), "point ({x:.3}, {y:.3})");
        }
    }
}

fn pts(list: &[(f64, f64)]) -> Vec<DVec3> {
    list.iter().map(|&(x, y)| DVec3::new(x, y, 0.0)).collect()
}

#[test]
fn a_bridge_never_crosses_another_hole() {
    // Square 0..10 and a tall bar-shaped hole A (x 2..3, y 1..9). B, listed first, sits right of A
    // and its nearest outline corners are on the left, behind A: the bridge must go round.
    let positions = pts(&[
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 10.0),
        (0.0, 10.0), // outline 0..4
        (3.5, 4.5),
        (3.5, 5.5),
        (4.5, 5.5),
        (4.5, 4.5), // B 4..8 (clockwise)
        (2.0, 1.0),
        (2.0, 9.0),
        (3.0, 9.0),
        (3.0, 1.0), // A 8..12 (clockwise)
    ]);
    let (b, a) = (vec![4, 5, 6, 7], vec![8, 9, 10, 11]);
    let pieces =
        bridge::split(&positions, &[0, 1, 2, 3], &[b.clone(), a.clone()], DVec3::Z).unwrap();
    assert!(pieces.iter().all(|f| is_convex(&positions, f, DVec3::Z)));
    assert_covers_exactly(&positions, &[&[0, 1, 2, 3], &b, &a], &pieces);
}

#[test]
fn holes_on_one_diagonal_do_not_overlap_each_others_bridges() {
    // Three small holes along the diagonal of a square: the nearest corners line up, so a
    // bridge could run along (or through a corner of) another one.
    let mut list = vec![(0.0, 0.0), (9.0, 0.0), (9.0, 9.0), (0.0, 9.0)];
    for c in [2.0, 4.0, 6.0] {
        list.extend([(c, c), (c, c + 1.0), (c + 1.0, c + 1.0), (c + 1.0, c)]);
    }
    let positions = pts(&list);
    let holes: Vec<Vec<u32>> = (0..3).map(|k| (4 + 4 * k..8 + 4 * k).collect()).collect();
    let pieces = bridge::split(&positions, &[0, 1, 2, 3], &holes, DVec3::Z).unwrap();
    assert!(pieces.iter().all(|f| is_convex(&positions, f, DVec3::Z)));
    let outer: &[u32] = &[0, 1, 2, 3];
    let loops: Vec<&[u32]> = std::iter::once(outer)
        .chain(holes.iter().map(Vec::as_slice))
        .collect();
    assert_covers_exactly(&positions, &loops, &pieces);
}

#[test]
fn a_hole_next_to_a_thin_slot_is_bridged_on_its_own_side() {
    // A thin slot (x 4.9..5.1, y 4..10) is cut in the outline. The hole left of it is nearest to
    // the right wall's tip (5.1, 4) as the crow flies, but the left wall is in the way.
    let positions = pts(&[
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 10.0),
        (5.1, 10.0),
        (5.1, 4.0),
        (4.9, 4.0),
        (4.9, 10.0),
        (0.0, 10.0), // outline 0..8
        (4.3, 4.6),
        (4.3, 5.2),
        (4.7, 5.2),
        (4.7, 4.6), // hole 8..12 (clockwise)
    ]);
    let outer: Vec<u32> = (0..8).collect();
    let hole: Vec<u32> = (8..12).collect();
    let pieces = bridge::split(&positions, &outer, std::slice::from_ref(&hole), DVec3::Z).unwrap();
    assert!(pieces.iter().all(|f| is_convex(&positions, f, DVec3::Z)));
    assert_covers_exactly(&positions, &[&outer, &hole], &pieces);
}

#[test]
fn bridged_pieces_cover_grid_regions_exactly() {
    let (positions, tris) = grid(7, 3, &[(2, 1), (4, 1)]);
    let faces = merge_faces(&positions, &tris);
    // Region = the bar 0..7 x 0..3 minus two unit squares (grid vertex (x, y) = 8 y + x).
    let outer: Vec<u32> = (0..=7)
        .chain((1..=3).map(|y| 7 + 8 * y))
        .chain((0..7).rev().map(|x| 24 + x))
        .chain((1..3).rev().map(|y| 8 * y))
        .collect();
    let hole = |x: u32| -> Vec<u32> {
        let id = |x: u32, y: u32| y * 8 + x;
        vec![id(x, 1), id(x, 2), id(x + 1, 2), id(x + 1, 1)]
    };
    assert_covers_exactly(&positions, &[&outer, &hole(2), &hole(4)], &faces);
}

#[test]
fn random_square_holes_are_always_covered_exactly() {
    // Deterministic pseudo-random layouts (an LCG, never the thread RNG): 2 to 5 axis-aligned
    // square holes in a 12 x 12 square, kept apart from each other and from the outline.
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut rand = move |n: u64| {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 33) % n
    };
    let (mut refused, mut total) = (0, 0);
    while total < 80 {
        let mut squares: Vec<(f64, f64, f64)> = Vec::new();
        for _ in 0..2 + rand(4) {
            let side = 0.5 + rand(8) as f64 * 0.1;
            let (x, y) = (1.0 + rand(100) as f64 * 0.09, 1.0 + rand(100) as f64 * 0.09);
            let apart = |&(x2, y2, s2): &(f64, f64, f64)| {
                (x - x2).abs() > s2.max(side) + 0.4 || (y - y2).abs() > s2.max(side) + 0.4
            };
            if x + side < 11.0 && y + side < 11.0 && squares.iter().all(apart) {
                squares.push((x, y, side));
            }
        }
        if squares.len() < 2 {
            continue;
        }
        total += 1;
        let mut list = vec![(0.0, 0.0), (12.0, 0.0), (12.0, 12.0), (0.0, 12.0)];
        for &(x, y, s) in &squares {
            list.extend([(x, y), (x, y + s), (x + s, y + s), (x + s, y)]);
        }
        let positions = pts(&list);
        let outer: Vec<u32> = (0..4).collect();
        let holes: Vec<Vec<u32>> = (0..squares.len() as u32)
            .map(|k| (4 + 4 * k..8 + 4 * k).collect())
            .collect();
        let Some(pieces) = bridge::split(&positions, &outer, &holes, DVec3::Z) else {
            refused += 1;
            continue;
        };
        assert!(
            pieces.iter().all(|f| is_convex(&positions, f, DVec3::Z)),
            "{squares:?}"
        );
        let loops: Vec<&[u32]> = std::iter::once(outer.as_slice())
            .chain(holes.iter().map(Vec::as_slice))
            .collect();
        assert_covers_exactly(&positions, &loops, &pieces);
    }
    assert!(
        refused * 10 <= total,
        "{refused} of {total} layouts were refused"
    );
}

fn v(x: f64, y: f64) -> DVec2 {
    DVec2::new(x, y)
}

#[test]
fn turns_are_signed_and_tolerant() {
    assert_eq!(turn(v(0.0, 0.0), v(1.0, 0.0), v(1.0, 1.0)), 1);
    assert_eq!(turn(v(0.0, 0.0), v(1.0, 0.0), v(1.0, -1.0)), -1);
    assert_eq!(turn(v(0.0, 0.0), v(1.0, 0.0), v(2.0, 0.0)), 0);
    assert_eq!(turn(v(0.0, 0.0), v(1e3, 0.0), v(2e3, 1e-9)), 0);
}

#[test]
fn a_direction_is_inside_an_angle_only_strictly() {
    // Convex corner at the origin between next = (1, 0) and prev = (0, 1) (counter-clockwise).
    let (prev, a, next) = (v(0.0, 1.0), v(0.0, 0.0), v(1.0, 0.0));
    assert!(inside_angle(prev, a, next, v(1.0, 1.0)));
    assert!(!inside_angle(prev, a, next, v(-1.0, -1.0)));
    assert!(!inside_angle(prev, a, next, v(2.0, 0.0)), "along an edge");
    assert!(
        !inside_angle(prev, a, next, v(0.0, 3.0)),
        "along the other edge"
    );
    // Reflex corner: prev = (1, 0), next = (0, 1) leaves three quadrants inside.
    let (prev, next) = (v(1.0, 0.0), v(0.0, 1.0));
    assert!(inside_angle(prev, a, next, v(-1.0, -1.0)));
    assert!(inside_angle(prev, a, next, v(-1.0, 1.0)));
    assert!(!inside_angle(prev, a, next, v(1.0, 1.0)));
    assert!(!inside_angle(prev, a, next, v(2.0, 0.0)), "along an edge");
    assert!(
        !inside_angle(prev, a, next, v(0.0, 2.0)),
        "along the other edge"
    );
    // Straight corner: the half plane on the left of the walk.
    let (prev, next) = (v(-1.0, 0.0), v(1.0, 0.0));
    assert!(inside_angle(prev, a, next, v(0.0, 1.0)));
    assert!(!inside_angle(prev, a, next, v(0.0, -1.0)));
}

#[test]
fn segments_meet_when_they_cross_or_touch() {
    let (p, q) = (v(0.0, 0.0), v(4.0, 0.0));
    assert!(meet(p, q, v(2.0, -1.0), v(2.0, 1.0)), "crossing");
    assert!(
        meet(p, q, v(2.0, 0.0), v(2.0, 1.0)),
        "an end on the segment"
    );
    assert!(meet(p, q, v(-1.0, 0.0), v(1.0, 0.0)), "overlapping");
    assert!(meet(p, q, v(2.0, 1.0), v(2.0, 0.0)), "the other way round");
    assert!(
        meet(v(2.0, 0.0), v(2.0, 1.0), p, q),
        "the segment end on the edge"
    );
    assert!(!meet(p, q, v(5.0, 0.0), v(6.0, 0.0)), "aligned, apart");
    assert!(!meet(p, q, v(2.0, 1.0), v(2.0, 3.0)), "apart");
    assert!(!meet(p, q, v(0.0, 1.0), v(4.0, 1.0)), "parallel");
}

#[test]
fn the_shortest_bridge_gives_the_fewest_pieces_around_a_square_hole() {
    // A square hole in a 12 x 12 square needs four convex pieces at least; the nearest corner is
    // the bridge that reaches it (a far corner leaves five when the hole sits off the diagonal).
    for (x, y, s) in [
        (1.0, 1.0, 1.0),
        (1.0, 1.0, 3.0),
        (2.0, 5.0, 2.0),
        (4.0, 4.0, 4.0),
    ] {
        let list = [
            (0.0, 0.0),
            (12.0, 0.0),
            (12.0, 12.0),
            (0.0, 12.0),
            (x, y),
            (x, y + s),
            (x + s, y + s),
            (x + s, y),
        ];
        let positions = pts(&list);
        let pieces = bridge::split(&positions, &[0, 1, 2, 3], &[vec![4, 5, 6, 7]], DVec3::Z);
        assert_eq!(
            pieces.map(|p| p.len()),
            Some(4),
            "hole at ({x}, {y}) of side {s}"
        );
    }
}
