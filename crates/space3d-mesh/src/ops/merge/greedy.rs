//! The simple fallback: greedy merge of neighbouring coplanar triangles into convex polygons.

use std::collections::HashMap;

use glam::DVec3;

use super::{TOL, area_vector};

/// Greedily merges triangles that share an edge and a plane into larger **convex** polygons.
/// Vertices are never removed, so the surface and its connectivity are unchanged.
pub(in crate::ops) fn merge_coplanar(positions: &[DVec3], triangles: &[Vec<u32>]) -> Vec<Vec<u32>> {
    let mut faces: Vec<Option<Vec<u32>>> = triangles.iter().cloned().map(Some).collect();
    let mut owner: HashMap<(u32, u32), usize> = HashMap::new();
    for (f, tri) in triangles.iter().enumerate() {
        for i in 0..3 {
            owner.insert((tri[i], tri[(i + 1) % 3]), f);
        }
    }
    for seed in 0..faces.len() {
        let Some(start) = faces[seed].clone() else {
            continue;
        };
        // The plane of the seed triangle stays the reference while the polygon grows.
        let normal = area_vector(positions, &start).normalize_or_zero();
        if normal == DVec3::ZERO {
            continue;
        }
        let origin = positions[start[0] as usize];
        let mut poly = start;
        let mut edge = 0;
        while edge < poly.len() {
            let (u, v) = (poly[edge], poly[(edge + 1) % poly.len()]);
            let grown = owner
                .get(&(v, u))
                .copied()
                .filter(|&other| other != seed)
                .and_then(|other| {
                    let candidate = faces[other].as_ref()?;
                    join(positions, &poly, edge, candidate, normal, origin).map(|p| (other, p))
                });
            match grown {
                Some((other, joined)) => {
                    for i in 0..joined.len() {
                        owner.insert((joined[i], joined[(i + 1) % joined.len()]), seed);
                    }
                    faces[other] = None;
                    poly = joined;
                    edge = 0;
                }
                None => edge += 1,
            }
        }
        faces[seed] = Some(poly);
    }
    faces.into_iter().flatten().collect()
}

/// `poly` and `other` joined across edge `edge` of `poly`, if `other` lies in the plane
/// (`normal`, `origin`), shares only that edge with `poly`, and the union is convex.
fn join(
    positions: &[DVec3],
    poly: &[u32],
    edge: usize,
    other: &[u32],
    normal: DVec3,
    origin: DVec3,
) -> Option<Vec<u32>> {
    let (u, v) = (poly[edge], poly[(edge + 1) % poly.len()]);
    let at = other.iter().position(|&x| x == u)?;
    // `other` runs v -> u, so its vertices after u, up to v excluded, are the new ones.
    let extra: Vec<u32> = (1..other.len() - 1)
        .map(|i| other[(at + i) % other.len()])
        .collect();
    let scale = poly
        .iter()
        .chain(&extra)
        .map(|&i| (positions[i as usize] - origin).length())
        .fold(0.0, f64::max);
    let flat = |&i: &u32| (positions[i as usize] - origin).dot(normal).abs() <= TOL * scale;
    if !extra.iter().all(flat) || area_vector(positions, other).dot(normal) <= 0.0 {
        return None;
    }
    // Sharing more than this edge would repeat a vertex in the joined polygon.
    if extra.iter().any(|x| poly.contains(x)) {
        return None;
    }
    // v, the rest of `poly` back to u, then the new vertices.
    let n = poly.len();
    let mut joined: Vec<u32> = (0..n).map(|i| poly[(edge + 1 + i) % n]).collect();
    debug_assert_eq!((joined[0], joined[n - 1]), (v, u));
    joined.extend(extra);
    let m = joined.len();
    let p = |i: usize| positions[joined[i % m] as usize];
    let convex = (0..m).all(|i| {
        let (e1, e2) = (p(i + 1) - p(i), p(i + 2) - p(i + 1));
        e1.cross(e2).dot(normal) >= -TOL * e1.length() * e2.length()
    });
    convex.then_some(joined)
}
