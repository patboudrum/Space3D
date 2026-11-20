//! Convex pieces of a flat region with holes (ADR-0155): every hole is joined to the outer
//! outline (or to a hole already joined) by a zero-width **bridge**, which turns the region into
//! one weakly simple polygon that [`concave::split`] clips and merges like any other.
//!
//! Only vertices of the region are used, so no vertex is added and no T-junction can appear.

use glam::{DVec2, DVec3};

use super::TOL;
use super::concave;

/// Splits the flat region bounded by `outer` (counter-clockwise) and the `holes` (clockwise,
/// disjoint from each other and from `outer`) into convex polygons, or returns `None` when a
/// bridge cannot be found or the region is too large to clip.
pub(super) fn split(
    positions: &[DVec3],
    outer: &[u32],
    holes: &[Vec<u32>],
    normal: DVec3,
) -> Option<Vec<Vec<u32>>> {
    let plane = Plane::new(positions, outer, normal);
    let mut ring = outer.to_vec();
    let mut pending: Vec<&[u32]> = holes.iter().map(Vec::as_slice).collect();
    while !pending.is_empty() {
        // The first hole, in input order, that sees the ring.
        let (k, hole_at, ring_at) = pending.iter().enumerate().find_map(|(k, hole)| {
            let (h, r) = find_bridge(&plane, &ring, hole, &pending)?;
            Some((k, h, r))
        })?;
        let hole = pending.remove(k);
        let mut joined = ring[..=ring_at].to_vec();
        joined.extend((0..hole.len()).map(|i| hole[(hole_at + i) % hole.len()]));
        joined.extend([hole[hole_at], ring[ring_at]]);
        joined.extend_from_slice(&ring[ring_at + 1..]);
        ring = joined;
    }
    concave::split(positions, &ring, normal)
}

/// The plane of the region, with 2-D coordinates and the vertices' places in it.
struct Plane<'a> {
    positions: &'a [DVec3],
    origin: DVec3,
    u: DVec3,
    v: DVec3,
}

impl<'a> Plane<'a> {
    fn new(positions: &'a [DVec3], outer: &[u32], normal: DVec3) -> Self {
        let origin = positions[outer[0] as usize];
        let u = normal.any_orthonormal_vector();
        Plane {
            positions,
            origin,
            u,
            v: normal.cross(u),
        }
    }

    fn at(&self, id: u32) -> DVec2 {
        let d = self.positions[id as usize] - self.origin;
        DVec2::new(d.dot(self.u), d.dot(self.v))
    }
}

/// Sign of the turn a → b → c: 1 left, -1 right, 0 aligned (relative tolerance).
pub(super) fn turn(a: DVec2, b: DVec2, c: DVec2) -> i8 {
    let (e1, e2) = (b - a, c - a);
    let cross = e1.perp_dot(e2);
    let limit = TOL * e1.length() * e2.length();
    match cross {
        x if x > limit => 1,
        x if x < -limit => -1,
        _ => 0,
    }
}

/// `b` lies strictly inside the interior angle at `a`, whose neighbours on the counter-clockwise
/// loop are `prev` and `next`.
pub(super) fn inside_angle(prev: DVec2, a: DVec2, next: DVec2, b: DVec2) -> bool {
    if turn(prev, a, next) >= 0 {
        turn(a, next, b) > 0 && turn(a, b, prev) > 0
    } else {
        !(turn(a, prev, b) >= 0 && turn(a, b, next) >= 0)
    }
}

/// The segments `p q` and `a b` meet (touching counts).
pub(super) fn meet(p: DVec2, q: DVec2, a: DVec2, b: DVec2) -> bool {
    let on = |s: DVec2, t: DVec2, x: DVec2| {
        x.x >= s.x.min(t.x) - 1e-12
            && x.x <= s.x.max(t.x) + 1e-12
            && x.y >= s.y.min(t.y) - 1e-12
            && x.y <= s.y.max(t.y) + 1e-12
    };
    let (o1, o2, o3, o4) = (turn(p, q, a), turn(p, q, b), turn(a, b, p), turn(a, b, q));
    (o1 * o2 < 0 && o3 * o4 < 0)
        || (o1 == 0 && on(p, q, a))
        || (o2 == 0 && on(p, q, b))
        || (o3 == 0 && on(a, b, p))
        || (o4 == 0 && on(a, b, q))
}

/// The shortest valid bridge from `hole` to `ring`: (corner of the hole, place in the ring).
/// A bridge is valid when it leaves the ring into the region and meets no edge but at its ends
/// (leaving the hole into the region follows: the hole's own edges are in the way otherwise).
fn find_bridge(
    plane: &Plane,
    ring: &[u32],
    hole: &[u32],
    pending: &[&[u32]],
) -> Option<(usize, usize)> {
    let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
    for (h, &hv) in hole.iter().enumerate() {
        for (r, &rv) in ring.iter().enumerate() {
            pairs.push(((plane.at(hv) - plane.at(rv)).length_squared(), h, r));
        }
    }
    pairs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let edges = |poly: &[u32]| -> Vec<(u32, u32)> {
        (0..poly.len())
            .map(|i| (poly[i], poly[(i + 1) % poly.len()]))
            .collect()
    };
    // Every edge still in the way: the ring, and every hole not joined yet (this one included).
    let mut obstacles = edges(ring);
    obstacles.extend(pending.iter().flat_map(|other| edges(other)));
    pairs.into_iter().find_map(|(_, h, r)| {
        let (ring_v, hole_v) = (ring[r], hole[h]);
        let (p, q) = (plane.at(ring_v), plane.at(hole_v));
        let n = ring.len();
        let (prev, next) = (plane.at(ring[(r + n - 1) % n]), plane.at(ring[(r + 1) % n]));
        let leaves_ring = inside_angle(prev, p, next, q);
        let clear = obstacles.iter().all(|&(a, b)| {
            [a, b].iter().any(|&e| e == ring_v || e == hole_v)
                || !meet(p, q, plane.at(a), plane.at(b))
        });
        (leaves_ring && clear).then_some((h, r))
    })
}
