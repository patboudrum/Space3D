//! Removal of the vertices lying on a straight line between their two neighbours.

use glam::DVec3;

use super::TOL;

/// Drops every vertex where exactly two faces meet and both see it as a straight corner.
///
/// Such a vertex has two edges only, so removing it from its two faces leaves no T-junction.
/// Repeats until nothing changes (a run of aligned vertices goes away over several rounds).
pub(super) fn remove_aligned(positions: &[DVec3], faces: &mut [Vec<u32>]) {
    loop {
        let mut corners: Vec<Vec<(usize, usize)>> = vec![Vec::new(); positions.len()];
        for (f, face) in faces.iter().enumerate() {
            for (i, &v) in face.iter().enumerate() {
                let list = &mut corners[v as usize];
                if list.len() < 3 {
                    list.push((f, i));
                }
            }
        }
        let mut gone = vec![false; positions.len()];
        // Neighbours of a vertex removed this round wait for the next one.
        let mut busy = vec![false; positions.len()];
        let mut left: Vec<usize> = faces.iter().map(Vec::len).collect();
        let mut removed = false;
        for v in 0..positions.len() {
            let &[(f1, i1), (f2, i2)] = corners[v].as_slice() else {
                continue;
            };
            if f1 == f2 || busy[v] || left[f1] <= 3 || left[f2] <= 3 {
                continue;
            }
            let around = |f: usize, i: usize| {
                let face = &faces[f];
                (
                    face[(i + face.len() - 1) % face.len()],
                    face[(i + 1) % face.len()],
                )
            };
            let (a, b) = around(f1, i1);
            // The second face walks the same two edges the other way round.
            if around(f2, i2) != (b, a) || busy[a as usize] || busy[b as usize] {
                continue;
            }
            if aligned(positions[a as usize], positions[v], positions[b as usize]) {
                gone[v] = true;
                [v, a as usize, b as usize]
                    .iter()
                    .for_each(|&x| busy[x] = true);
                left[f1] -= 1;
                left[f2] -= 1;
                removed = true;
            }
        }
        if !removed {
            return;
        }
        for face in faces.iter_mut() {
            face.retain(|&v| !gone[v as usize]);
        }
    }
}

/// `b` continues in the direction of `a -> v` (not a reversal).
fn aligned(a: DVec3, v: DVec3, b: DVec3) -> bool {
    let (e1, e2) = (v - a, b - v);
    e1.dot(e2) > 0.0 && e1.cross(e2).length() <= TOL * e1.length() * e2.length()
}
