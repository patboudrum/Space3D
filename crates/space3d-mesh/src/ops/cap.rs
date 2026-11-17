//! Closing the ring of points left around a bevelled corner.
//!
//! The ring lists, in rotation order around the corner, `k` groups of `segments` points: the
//! first of a group is where a bevel (or an edge) meets the corner, the others follow the profile
//! up to the next group. The cap is a single flat polygon for a chamfer; for a round profile it is
//! a grid of quads (even number of segments) or a fan of triangles around a pole (odd one: an
//! odd ring cannot be cut in quads only).

use glam::DVec3;

use super::profile::Rails;

/// Fraction of the way the pole of a round cap is pulled towards the original vertex, at full
/// profile (for a box corner, about a sphere patch).
const POLE_PULL: f64 = 0.3;

/// Faces that close `ring` (rotation order, see the module docs) around the original vertex
/// `pivot`, wound opposite to the rotation (the winding of the faces of the mesh). New points
/// are appended to `positions`.
pub(super) fn close_ring(
    positions: &mut Vec<DVec3>,
    rails: &Rails,
    pivot: DVec3,
    ring: &[u32],
) -> Vec<Vec<u32>> {
    let faces = if !rails.is_round() {
        vec![ring.to_vec()]
    } else {
        let sum: DVec3 = ring.iter().map(|&i| positions[i as usize]).sum();
        let pole = (sum / ring.len() as f64).lerp(pivot, POLE_PULL * rails.profile());
        let n = rails.segments() as usize;
        if n.is_multiple_of(2) && ring.len() >= 3 * n && ring.len().is_multiple_of(n) {
            grid(positions, ring, n, pole)
        } else {
            fan(positions, ring, pole)
        }
    };
    faces
        .into_iter()
        .map(|mut f| {
            f.reverse();
            f
        })
        .collect()
}

fn push(positions: &mut Vec<DVec3>, p: DVec3) -> u32 {
    positions.push(p);
    positions.len() as u32 - 1
}

/// Triangles from the pole to every edge of the ring.
fn fan(positions: &mut Vec<DVec3>, ring: &[u32], pole: DVec3) -> Vec<Vec<u32>> {
    let pole = push(positions, pole);
    (0..ring.len())
        .map(|j| vec![pole, ring[(j + ring.len() - 1) % ring.len()], ring[j]])
        .collect()
}

/// One grid of `(n/2)²` quads per group, centred on the first point of the group. The grids meet
/// along straight spokes from the pole to the middle of each arc between two groups; their
/// inner points are a Coons blend of the four sides.
fn grid(positions: &mut Vec<DVec3>, ring: &[u32], n: usize, pole: DVec3) -> Vec<Vec<u32>> {
    let (len, h) = (ring.len(), n / 2);
    let k = len / n;
    let pole_id = push(positions, pole);
    let at = |positions: &[DVec3], id: u32| positions[id as usize];
    // spokes[j]: inner points from the pole to the middle of the arc after group j.
    let spokes: Vec<Vec<u32>> = (0..k)
        .map(|j| {
            let end = at(positions, ring[(j * n + h) % len]);
            (1..h)
                .map(|t| push(positions, pole.lerp(end, t as f64 / h as f64)))
                .collect()
        })
        .collect();
    let mut faces = Vec::new();
    for i in 0..k {
        let mid_before = (i * n + len - h) % len;
        let (before, after) = (&spokes[(i + k - 1) % k], &spokes[i]);
        // g[x][y]: x runs from the pole to the arc before the group, y to the arc after it.
        let mut g = vec![vec![pole_id; h + 1]; h + 1];
        for t in 0..=h {
            g[h][t] = ring[(mid_before + t) % len];
            g[t][h] = ring[(i * n + h + len - t) % len];
            if (1..h).contains(&t) {
                g[t][0] = before[t - 1];
                g[0][t] = after[t - 1];
            }
        }
        for x in 1..h {
            for y in 1..h {
                let p = |a: usize, b: usize| at(positions, g[a][b]);
                let (u, v) = (x as f64 / h as f64, y as f64 / h as f64);
                let blend = (1.0 - u) * p(0, y) + u * p(h, y) + (1.0 - v) * p(x, 0) + v * p(x, h)
                    - ((1.0 - u) * (1.0 - v) * p(0, 0)
                        + u * (1.0 - v) * p(h, 0)
                        + (1.0 - u) * v * p(0, h)
                        + u * v * p(h, h));
                g[x][y] = push(positions, blend);
            }
        }
        for x in 0..h {
            for y in 0..h {
                faces.push(vec![g[x][y], g[x + 1][y], g[x + 1][y + 1], g[x][y + 1]]);
            }
        }
    }
    faces
}
