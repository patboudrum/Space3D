//! Welding of the copies of an array: vertices of *different* copies that lie within a distance
//! of each other become one, faces that end up with fewer than three corners are dropped, and so
//! are the pairs of faces that now coincide back to back (the walls between touching copies).

use std::collections::{BTreeMap, HashMap};

use glam::DVec3;

/// The vertex each vertex is welded to (the lowest index of its group). Vertices are laid out
/// copy after copy, `per_copy` of them in each; two vertices of the same copy are never welded
/// directly. Deterministic: vertices are visited in index order.
pub(super) fn weld_map(positions: &[DVec3], per_copy: usize, distance: f64) -> Vec<u32> {
    let cell = distance.max(1e-9);
    let key = |p: DVec3| {
        [
            (p.x / cell).floor() as i64,
            (p.y / cell).floor() as i64,
            (p.z / cell).floor() as i64,
        ]
    };
    let mut parent: Vec<u32> = (0..positions.len() as u32).collect();
    let mut grid: HashMap<[i64; 3], Vec<u32>> = HashMap::new();
    for (v, &p) in positions.iter().enumerate() {
        let [cx, cy, cz] = key(p);
        for (dx, dy, dz) in neighbours() {
            let Some(bucket) = grid.get(&[cx + dx, cy + dy, cz + dz]) else {
                continue;
            };
            for &u in bucket {
                let near = positions[u as usize].distance(p) <= distance;
                if near && u as usize / per_copy != v / per_copy {
                    union(&mut parent, u, v as u32);
                }
            }
        }
        grid.entry([cx, cy, cz]).or_default().push(v as u32);
    }
    (0..positions.len() as u32)
        .map(|v| find(&mut parent, v))
        .collect()
}

fn neighbours() -> impl Iterator<Item = (i64, i64, i64)> {
    (-1..=1).flat_map(|x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| (x, y, z))))
}

fn find(parent: &mut [u32], mut v: u32) -> u32 {
    while parent[v as usize] != v {
        parent[v as usize] = parent[parent[v as usize] as usize];
        v = parent[v as usize];
    }
    v
}

/// Joins two groups, the lowest index becoming the root.
fn union(parent: &mut [u32], a: u32, b: u32) {
    let (a, b) = (find(parent, a), find(parent, b));
    parent[a.max(b) as usize] = a.min(b);
}

/// Faces after welding: corners replaced by their group, repeated corners removed, then the
/// degenerate faces and the back-to-back pairs dropped. Returns the faces and, for each, the
/// index of the face it was in before.
pub(super) fn weld_faces(faces: &[Vec<u32>], weld: &[u32]) -> (Vec<Vec<u32>>, Vec<usize>) {
    let mut kept: Vec<(Vec<u32>, usize)> = Vec::new();
    for (index, face) in faces.iter().enumerate() {
        let mut corners: Vec<u32> = Vec::with_capacity(face.len());
        for &v in face {
            let v = weld[v as usize];
            if corners.last() != Some(&v) {
                corners.push(v);
            }
        }
        while corners.len() > 1 && corners.first() == corners.last() {
            corners.pop();
        }
        if corners.len() >= 3 {
            kept.push((corners, index));
        }
    }
    // Group by vertex set; a group of exactly two faces turned against each other is a wall.
    let mut groups: BTreeMap<Vec<u32>, Vec<usize>> = BTreeMap::new();
    for (i, (corners, _)) in kept.iter().enumerate() {
        let mut set = corners.clone();
        set.sort_unstable();
        groups.entry(set).or_default().push(i);
    }
    let mut dropped = vec![false; kept.len()];
    for members in groups.values() {
        if let [a, b] = members[..] {
            let reversed: Vec<u32> = kept[b].0.iter().rev().copied().collect();
            if same_cycle(&kept[a].0, &reversed) {
                dropped[a] = true;
                dropped[b] = true;
            }
        }
    }
    kept.into_iter()
        .zip(dropped)
        .filter(|(_, gone)| !gone)
        .map(|((corners, index), _)| (corners, index))
        .unzip()
}

/// Whether two corner lists are the same cycle (same order, any starting corner).
fn same_cycle(a: &[u32], b: &[u32]) -> bool {
    a.len() == b.len()
        && b.iter()
            .position(|&v| v == a[0])
            .is_some_and(|shift| (0..a.len()).all(|i| a[i] == b[(i + shift) % b.len()]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity(n: u32) -> Vec<u32> {
        (0..n).collect()
    }

    #[test]
    fn only_back_to_back_pairs_are_walls() {
        let id = identity(4);
        // Turned against each other (any starting corner): both go.
        let (faces, _) = weld_faces(&[vec![0, 1, 2], vec![0, 2, 1]], &id);
        assert!(faces.is_empty());
        let (faces, _) = weld_faces(&[vec![0, 1, 2], vec![1, 0, 2]], &id);
        assert!(faces.is_empty());
        // Same way round: not a wall, both stay (the mesh builder refuses them later).
        let (faces, from) = weld_faces(&[vec![0, 1, 2], vec![2, 0, 1]], &id);
        assert_eq!((faces.len(), from), (2, vec![0, 1]));
        // Three faces on one vertex set are not a pair: none is dropped.
        let (faces, _) = weld_faces(&[vec![0, 1, 2], vec![0, 2, 1], vec![0, 1, 2]], &id);
        assert_eq!(faces.len(), 3);
        // Other faces keep their place and their origin.
        let (faces, from) = weld_faces(&[vec![0, 1, 3], vec![0, 1, 2], vec![0, 2, 1]], &id);
        assert_eq!((faces, from), (vec![vec![0, 1, 3]], vec![0]));
    }

    #[test]
    fn faces_that_collapse_are_dropped() {
        // Corners 1 and 2 are welded: the triangle loses an edge and disappears, the quad
        // becomes a triangle.
        let weld = vec![0, 1, 1, 3, 4];
        let (faces, from) = weld_faces(&[vec![0, 1, 2], vec![1, 2, 3, 4]], &weld);
        assert_eq!((faces, from), (vec![vec![1, 3, 4]], vec![1]));
        // A cycle that comes back on its first corner.
        let weld = vec![0, 1, 0, 3, 4];
        let (faces, _) = weld_faces(&[vec![0, 1, 2]], &weld);
        assert!(faces.is_empty(), "{faces:?}");
    }

    #[test]
    fn a_group_is_welded_to_its_lowest_vertex_across_copies_only() {
        // Three copies of two vertices; each copy's two vertices are 0.0005 apart.
        let x = |x: f64| DVec3::new(x, 0.0, 0.0);
        let positions = [x(0.0), x(0.0005), x(0.0), x(0.0005), x(5.0), x(5.0005)];
        let map = weld_map(&positions, 2, 0.001);
        // 0 and 1 of copy 0 are not welded to each other, but each meets one of copy 1; that
        // links all four (0-2, 0-3, 1-2, 1-3) into one group of lowest index 0.
        assert_eq!(map, vec![0, 0, 0, 0, 4, 5]);
        // A smaller distance only welds the vertices that coincide: two groups, not one.
        let map = weld_map(&positions, 2, 0.0001);
        assert_eq!(map, vec![0, 1, 0, 1, 4, 5]);
    }
}
