//! Convex pieces of a concave, hole-free planar polygon: ear clipping, then the greedy merge of
//! the triangles (Hertel–Mehlhorn). Several starting points are tried and the best result kept.

use glam::DVec3;

use super::greedy::merge_coplanar;
use super::{TOL, area_vector};

/// Polygons with more corners than this are not re-triangulated (the clipping is cubic).
const MAX_CORNERS: usize = 200;
/// Different starting corners tried for the ear clipping.
const STARTS: usize = 16;

/// Splits the counter-clockwise polygon `poly` (flat, normal `normal`) into convex polygons, or
/// returns `None` if it is too large or the clipping gets stuck.
pub(super) fn split(positions: &[DVec3], poly: &[u32], normal: DVec3) -> Option<Vec<Vec<u32>>> {
    let n = poly.len();
    if !(3..=MAX_CORNERS).contains(&n) {
        return None;
    }
    let starts = n.min(STARTS);
    (0..starts)
        .filter_map(|s| pieces_from(positions, poly, normal, s * n / starts))
        .min_by_key(Vec::len)
}

/// The pieces obtained when the ear clipping starts `rotation` corners after the first one.
pub(super) fn pieces_from(
    positions: &[DVec3],
    poly: &[u32],
    normal: DVec3,
    rotation: usize,
) -> Option<Vec<Vec<u32>>> {
    let mut rotated = poly.to_vec();
    rotated.rotate_left(rotation % poly.len());
    let triangles = clip_ears(positions, &rotated, normal)?;
    Some(merge_coplanar(positions, &triangles))
}

/// Ear clipping: repeatedly cuts off a convex corner whose triangle holds no other corner.
pub(super) fn clip_ears(positions: &[DVec3], poly: &[u32], normal: DVec3) -> Option<Vec<Vec<u32>>> {
    let mut ring = poly.to_vec();
    let mut triangles = Vec::with_capacity(poly.len() - 2);
    let mut at = 0;
    while ring.len() > 3 {
        let m = ring.len();
        let ear = (0..m)
            .map(|k| (at + k) % m)
            .find(|&i| is_ear(positions, &ring, i, normal))?;
        let (a, b) = (ring[(ear + m - 1) % m], ring[(ear + 1) % m]);
        triangles.push(vec![a, ring[ear], b]);
        ring.remove(ear);
        at = ear % ring.len();
    }
    // The last triangle must have an area, or the polygon was degenerate.
    (area_vector(positions, &ring).dot(normal) > 0.0).then(|| {
        triangles.push(ring);
        triangles
    })
}

/// Corner `i` of `ring` turns left strictly and no other corner is inside or on its triangle.
fn is_ear(positions: &[DVec3], ring: &[u32], i: usize, normal: DVec3) -> bool {
    let m = ring.len();
    let (ia, ib) = (ring[(i + m - 1) % m], ring[(i + 1) % m]);
    let at = |v: u32| positions[v as usize];
    let (a, c, b) = (at(ia), at(ring[i]), at(ib));
    let (e1, e2) = (c - a, b - c);
    if e1.cross(e2).dot(normal) <= TOL * e1.length() * e2.length() {
        return false;
    }
    let outside = |x: DVec3, y: DVec3, q: DVec3| {
        let edge = y - x;
        edge.cross(q - x).dot(normal) < -TOL * edge.length() * (q - x).length()
    };
    ring.iter()
        .filter(|&&v| v != ia && v != ring[i] && v != ib)
        .all(|&v| {
            let q = at(v);
            outside(a, c, q) || outside(c, b, q) || outside(b, a, q)
        })
}
