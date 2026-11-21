//! Repair of a face soup that is not a manifold: consistent winding, then vertices split so
//! that every edge joins at most two faces and every vertex has a single fan of faces.

use std::collections::{HashMap, VecDeque};

use glam::DVec3;

use crate::{HalfEdgeMesh, MeshError};

/// A mesh built by [`repair_polygons`], with what had to change.
#[derive(Debug, Clone)]
pub struct Repaired {
    /// The valid mesh. Faces keep the order and the size they had in the input.
    pub mesh: HalfEdgeMesh,
    /// Faces whose corner order was reversed to agree with their neighbours (or, for a closed
    /// piece that was inside out, to face outwards).
    pub flipped_faces: usize,
    /// Which faces were reversed (one flag per input face), for callers that carry per-corner
    /// data: a reversed face lists its corners the other way round.
    pub flipped: Vec<bool>,
    /// Vertices added by splitting: pinched vertices and the ends of unjoined edges.
    pub split_vertices: usize,
    /// Edges left unjoined: a third (or fourth...) face on one edge, or two faces that cannot be
    /// wound consistently (a twisted strip).
    pub cut_edges: usize,
}

impl Repaired {
    /// Whether the input really had to be altered (and not just stripped of unused vertices).
    pub fn changed(&self) -> bool {
        self.flipped_faces + self.split_vertices + self.cut_edges > 0
    }
}

/// One side of an edge: the face and whether it runs from the smaller vertex to the larger.
type Side = (usize, bool);
type Edge = (u32, u32);

/// Turns polygons that [`HalfEdgeMesh::from_polygons`] rejects into a valid mesh.
///
/// 1. Each edge shared by two faces joins them; on an edge with more faces, the first face and
///    the first one wound oppositely (else the second) stay joined and the others are cut.
/// 2. Faces are re-wound so that joined faces agree (the lowest face of each piece keeps its
///    winding); a join that cannot agree (twisted strip) is cut. A closed piece with a negative
///    volume is turned inside out.
/// 3. Around each vertex, faces joined by an edge keep one vertex; the other groups get a copy.
///
/// Positions the faces do not use are dropped. Faces must be well formed (3 or more distinct
/// in-range corners); the result is checked by `from_polygons` and may still be refused
/// (for instance when cut faces end up sharing both ends of an edge): callers then keep the
/// faces apart.
pub fn repair_polygons(positions: &[DVec3], faces: &[Vec<u32>]) -> Result<Repaired, MeshError> {
    for (f, face) in faces.iter().enumerate() {
        if face.len() < 3 {
            return Err(MeshError::FaceTooSmall {
                face: f,
                len: face.len(),
            });
        }
        for (k, &v) in face.iter().enumerate() {
            if v as usize >= positions.len() {
                return Err(MeshError::VertexOutOfRange {
                    face: f,
                    vertex: v,
                    count: positions.len(),
                });
            }
            if face[..k].contains(&v) {
                return Err(MeshError::RepeatedVertex { face: f, vertex: v });
            }
        }
    }
    let (mut pairs, adjacent) = join_edges(faces);
    let flip = wind(positions, faces, &mut pairs, &adjacent);
    let oriented: Vec<Vec<u32>> = faces
        .iter()
        .zip(&flip)
        .map(|(face, &flipped)| {
            let mut face = face.clone();
            if flipped {
                face.reverse();
            }
            face
        })
        .collect();
    let cut_edges = count_cut(faces, &pairs);
    let (new_positions, new_faces, used) = split_vertices(positions, &oriented, &pairs);
    let mesh = HalfEdgeMesh::from_polygons(&new_positions, &new_faces)?;
    Ok(Repaired {
        mesh,
        flipped_faces: flip.iter().filter(|&&f| f).count(),
        flipped: flip,
        split_vertices: new_positions.len() - used,
        cut_edges,
    })
}

/// Edges that join two faces, and for each face the edges it is joined through.
fn join_edges(faces: &[Vec<u32>]) -> (HashMap<Edge, [Side; 2]>, Vec<Vec<Edge>>) {
    let mut users: HashMap<Edge, Vec<Side>> = HashMap::new();
    for (f, face) in faces.iter().enumerate() {
        for k in 0..face.len() {
            let (a, b) = (face[k], face[(k + 1) % face.len()]);
            users
                .entry((a.min(b), a.max(b)))
                .or_default()
                .push((f, a < b));
        }
    }
    let mut pairs = HashMap::new();
    let mut adjacent = vec![Vec::new(); faces.len()];
    for (edge, sides) in users {
        let pair = match sides.as_slice() {
            [a, b] => Some([*a, *b]),
            // The first face and, preferably, one that already runs the other way.
            [first, rest @ ..] if rest.len() > 1 => rest
                .iter()
                .find(|s| s.1 != first.1)
                .or(rest.first())
                .map(|other| [*first, *other]),
            _ => None,
        };
        if let Some(pair) = pair {
            adjacent[pair[0].0].push(edge);
            adjacent[pair[1].0].push(edge);
            pairs.insert(edge, pair);
        }
    }
    // Hash order must not leak into the result.
    for edges in &mut adjacent {
        edges.sort_unstable();
    }
    (pairs, adjacent)
}

/// Which faces to reverse so joined faces agree. Joins that cannot agree are removed from
/// `pairs`.
fn wind(
    positions: &[DVec3],
    faces: &[Vec<u32>],
    pairs: &mut HashMap<Edge, [Side; 2]>,
    adjacent: &[Vec<Edge>],
) -> Vec<bool> {
    let mut flip = vec![false; faces.len()];
    let mut seen = vec![false; faces.len()];
    for start in 0..faces.len() {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut piece = vec![start];
        let mut queue = VecDeque::from([start]);
        while let Some(f) = queue.pop_front() {
            for edge in &adjacent[f] {
                let Some(&[a, b]) = pairs.get(edge) else {
                    continue;
                };
                let (mine, other) = if a.0 == f { (a, b) } else { (b, a) };
                let wanted = other.1 ^ !(mine.1 ^ flip[f]);
                if !seen[other.0] {
                    seen[other.0] = true;
                    flip[other.0] = wanted;
                    piece.push(other.0);
                    queue.push_back(other.0);
                } else if flip[other.0] != wanted {
                    pairs.remove(edge);
                }
            }
        }
        let closed = piece.iter().all(|&f| {
            adjacent[f].iter().all(|e| pairs.contains_key(e)) && faces[f].len() == adjacent[f].len()
        });
        if closed && volume(positions, faces, &flip, &piece) < 0.0 {
            piece.iter().for_each(|&f| flip[f] = !flip[f]);
        }
    }
    flip
}

/// Signed volume of a piece (positive when it faces outwards), with the current flips.
fn volume(positions: &[DVec3], faces: &[Vec<u32>], flip: &[bool], piece: &[usize]) -> f64 {
    piece
        .iter()
        .map(|&f| {
            let p = |i: usize| positions[faces[f][i] as usize];
            let sum: f64 = (1..faces[f].len() - 1)
                .map(|i| p(0).dot(p(i).cross(p(i + 1))))
                .sum();
            if flip[f] { -sum } else { sum }
        })
        .sum()
}

/// Edges of two or more faces that do not all join: a surplus face, or a join given up for
/// winding.
fn count_cut(faces: &[Vec<u32>], pairs: &HashMap<Edge, [Side; 2]>) -> usize {
    let mut uses: HashMap<Edge, usize> = HashMap::new();
    for face in faces {
        for k in 0..face.len() {
            let (a, b) = (face[k], face[(k + 1) % face.len()]);
            *uses.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    uses.iter()
        .filter(|&(e, &n)| n > 2 || (n == 2 && !pairs.contains_key(e)))
        .count()
}

/// Gives each group of corners joined around a vertex its own vertex.
fn split_vertices(
    positions: &[DVec3],
    faces: &[Vec<u32>],
    pairs: &HashMap<Edge, [Side; 2]>,
) -> (Vec<DVec3>, Vec<Vec<u32>>, usize) {
    let mut offset = Vec::with_capacity(faces.len());
    let mut total = 0;
    for face in faces {
        offset.push(total);
        total += face.len();
    }
    let mut parent: Vec<usize> = (0..total).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let corner = |f: usize, v: u32| offset[f] + faces[f].iter().position(|&x| x == v).unwrap_or(0);
    for (&(lo, hi), &[a, b]) in pairs {
        for v in [lo, hi] {
            let (x, y) = (
                root(&mut parent, corner(a.0, v)),
                root(&mut parent, corner(b.0, v)),
            );
            parent[x.max(y)] = x.min(y);
        }
    }
    let mut new_positions = Vec::new();
    let mut ids: HashMap<usize, u32> = HashMap::new();
    let mut used = vec![false; positions.len()];
    let mut new_faces = Vec::with_capacity(faces.len());
    for (f, face) in faces.iter().enumerate() {
        let mut out = Vec::with_capacity(face.len());
        for (k, &v) in face.iter().enumerate() {
            used[v as usize] = true;
            let r = root(&mut parent, offset[f] + k);
            let id = *ids.entry(r).or_insert_with(|| {
                new_positions.push(positions[v as usize]);
                (new_positions.len() - 1) as u32
            });
            out.push(id);
        }
        new_faces.push(out);
    }
    (
        new_positions,
        new_faces,
        used.into_iter().filter(|&u| u).count(),
    )
}
