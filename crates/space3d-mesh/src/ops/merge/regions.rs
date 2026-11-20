//! Maximal coplanar regions of a triangle soup, each turned into one convex polygon when it can.

use std::collections::HashMap;

use glam::DVec3;

use super::concave;
use super::greedy::merge_coplanar;
use super::{TOL, area_vector};

const NONE: usize = usize::MAX;

/// Triangles regrouped region by region (see the module documentation of [`super`]).
pub(super) fn merge(positions: &[DVec3], triangles: &[Vec<u32>]) -> Vec<Vec<u32>> {
    let mut owner: HashMap<(u32, u32), usize> = HashMap::new();
    for (f, tri) in triangles.iter().enumerate() {
        for i in 0..3 {
            owner.insert((tri[i], tri[(i + 1) % 3]), f);
        }
    }
    // `region_of[t]` is the seed triangle of the region of `t`.
    let mut region_of = vec![NONE; triangles.len()];
    let mut out = Vec::new();
    for seed in 0..triangles.len() {
        if region_of[seed] != NONE {
            continue;
        }
        region_of[seed] = seed;
        let normal = area_vector(positions, &triangles[seed]).normalize_or_zero();
        if normal == DVec3::ZERO {
            out.push(triangles[seed].clone());
            continue;
        }
        let members = grow(positions, triangles, &owner, &mut region_of, seed, normal);
        let outline = outline(triangles, &members, &owner, &region_of)
            .filter(|poly| same_area(positions, triangles, &members, poly));
        let pieces = outline.and_then(|poly| match is_convex(positions, &poly, normal) {
            true => Some(vec![poly]),
            false => concave::split(positions, &poly, normal),
        });
        // The greedy merge of the original triangles is the reference: it also handles holes.
        let subset: Vec<Vec<u32>> = members.iter().map(|&t| triangles[t].clone()).collect();
        let greedy = || merge_coplanar(positions, &subset);
        out.extend(match pieces {
            Some(pieces) if pieces.len() == 1 => pieces,
            Some(pieces) => {
                let reference = greedy();
                if pieces.len() <= reference.len() {
                    pieces
                } else {
                    reference
                }
            }
            None => greedy(),
        });
    }
    out
}

/// Triangles reachable from `seed` through shared edges while staying in its plane.
fn grow(
    positions: &[DVec3],
    triangles: &[Vec<u32>],
    owner: &HashMap<(u32, u32), usize>,
    region_of: &mut [usize],
    seed: usize,
    normal: DVec3,
) -> Vec<usize> {
    let origin = positions[triangles[seed][0] as usize];
    let mut members = vec![seed];
    let mut next = 0;
    while next < members.len() {
        let tri = &triangles[members[next]];
        next += 1;
        for k in 0..3 {
            let Some(&other) = owner.get(&(tri[(k + 1) % 3], tri[k])) else {
                continue;
            };
            if region_of[other] == NONE && coplanar(positions, &triangles[other], normal, origin) {
                region_of[other] = seed;
                members.push(other);
            }
        }
    }
    members.sort_unstable();
    members
}

/// `tri` lies in the plane (`normal`, `origin`) and faces the same way.
fn coplanar(positions: &[DVec3], tri: &[u32], normal: DVec3, origin: DVec3) -> bool {
    let p = |&i: &u32| positions[i as usize] - origin;
    let scale = tri.iter().map(|i| p(i).length()).fold(0.0, f64::max);
    tri.iter().all(|i| p(i).dot(normal).abs() <= TOL * scale)
        && area_vector(positions, tri).dot(normal) > 0.0
}

/// The single closed loop bounding the region, counter-clockwise, or `None` when the region
/// has a hole or touches itself (several boundary edges leave the same vertex).
fn outline(
    triangles: &[Vec<u32>],
    members: &[usize],
    owner: &HashMap<(u32, u32), usize>,
    region_of: &[usize],
) -> Option<Vec<u32>> {
    let id = region_of[members[0]];
    let mut next: HashMap<u32, u32> = HashMap::new();
    let mut first = None;
    for &t in members {
        let tri = &triangles[t];
        for k in 0..3 {
            let (u, v) = (tri[k], tri[(k + 1) % 3]);
            let inside = owner.get(&(v, u)).is_some_and(|&o| region_of[o] == id);
            if !inside {
                next.insert(u, v).is_none().then_some(())?;
                first.get_or_insert(u);
            }
        }
    }
    let start = first?;
    let mut poly = vec![start];
    let mut at = *next.get(&start)?;
    while at != start {
        if poly.len() > next.len() {
            return None;
        }
        poly.push(at);
        at = *next.get(&at)?;
    }
    (poly.len() == next.len() && poly.len() >= 3).then_some(poly)
}

/// Every corner of `poly` turns left, or goes straight on (a reversal is refused).
pub(super) fn is_convex(positions: &[DVec3], poly: &[u32], normal: DVec3) -> bool {
    let m = poly.len();
    let p = |i: usize| positions[poly[i % m] as usize];
    (0..m).all(|i| {
        let (e1, e2) = (p(i + 1) - p(i), p(i + 2) - p(i + 1));
        let turn = e1.cross(e2).dot(normal);
        let limit = TOL * e1.length() * e2.length();
        turn > limit || (turn >= -limit && e1.dot(e2) > 0.0)
    })
}

/// The outline encloses what the triangles cover (a sanity check against overlaps).
fn same_area(positions: &[DVec3], triangles: &[Vec<u32>], members: &[usize], poly: &[u32]) -> bool {
    let areas = members
        .iter()
        .map(|&t| area_vector(positions, &triangles[t]));
    let (sum, total) = areas.fold((DVec3::ZERO, 0.0), |(s, t), a| (s + a, t + a.length()));
    (area_vector(positions, poly) - sum).length() <= TOL * total
}
