//! The geometry of one rock: a lumpy icosphere, plain data (no mesh type) so this crate stays
//! free of the mesh kernel.
//!
//! The vertices of a coarse rock are a subset of the vertices of a finer one with the same seed
//! (same direction, same radius), so the levels of detail of a rock share their silhouette and the
//! finest one contains the others.

use std::collections::BTreeMap;

use crate::sky::fbm;
use crate::world::unit;

/// Finest subdivision level accepted by [`rock_geometry`] (20 x 4^4 = 5 120 triangles).
pub const MAX_ROCK_DETAIL: u32 = 4;

/// A closed triangle mesh around the origin, counter-clockwise seen from outside.
#[derive(Debug, Clone, PartialEq)]
pub struct RockGeometry {
    /// Vertex positions (the average radius is about 1).
    pub positions: Vec<[f64; 3]>,
    /// Triangles, as vertex indices.
    pub triangles: Vec<[u32; 3]>,
}

/// Distance of the rock's surface from its centre in the unit direction `d`: `1` for a sphere,
/// lumpy and dented as `roughness` (`0..=1`) grows.
pub fn rock_radius(seed: u64, roughness: f32, d: [f32; 3]) -> f32 {
    let mut s = seed ^ 0x0C0F_FEE5;
    let offset = [0, 1, 2].map(|_| unit(&mut s) * 64.0);
    let at = |freq: f32, shift: f32| {
        fbm([
            d[0] * freq + offset[0] + shift,
            d[1] * freq + offset[1],
            d[2] * freq + offset[2] - shift,
        ])
    };
    let lumps = at(1.4, 0.0) - 0.5;
    let dents = at(4.5, 9.0) - 0.5;
    (1.0 + roughness * (1.0 * lumps + 0.35 * dents)).clamp(0.35, 1.8)
}

/// A rock of subdivision level `detail` (`0..=`[`MAX_ROCK_DETAIL`], clamped): 20, 80, 320, 1 280
/// or 5 120 triangles.
pub fn rock_geometry(seed: u64, roughness: f32, detail: u32) -> RockGeometry {
    let (mut dirs, mut triangles) = icosahedron();
    for _ in 0..detail.min(MAX_ROCK_DETAIL) {
        (dirs, triangles) = subdivide(dirs, &triangles);
    }
    let positions = dirs
        .iter()
        .map(|&d| {
            let r = f64::from(rock_radius(seed, roughness, d.map(|c| c as f32)));
            d.map(|c| c * r)
        })
        .collect();
    RockGeometry {
        positions,
        triangles,
    }
}

/// The 12 vertices (unit length) and 20 faces of the regular icosahedron.
fn icosahedron() -> (Vec<[f64; 3]>, Vec<[u32; 3]>) {
    let t = (1.0 + 5.0_f64.sqrt()) / 2.0;
    let raw = [
        [-1.0, t, 0.0],
        [1.0, t, 0.0],
        [-1.0, -t, 0.0],
        [1.0, -t, 0.0],
        [0.0, -1.0, t],
        [0.0, 1.0, t],
        [0.0, -1.0, -t],
        [0.0, 1.0, -t],
        [t, 0.0, -1.0],
        [t, 0.0, 1.0],
        [-t, 0.0, -1.0],
        [-t, 0.0, 1.0],
    ];
    let dirs = raw.iter().map(|&v| normalize(v)).collect();
    let faces = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    (dirs, faces)
}

fn normalize(v: [f64; 3]) -> [f64; 3] {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    v.map(|c| c / n)
}

/// Splits every triangle in four, the new vertices pushed out onto the unit sphere. Midpoints
/// are shared through an ordered map: the numbering never depends on a hash order.
fn subdivide(mut dirs: Vec<[f64; 3]>, triangles: &[[u32; 3]]) -> (Vec<[f64; 3]>, Vec<[u32; 3]>) {
    let mut cache: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    let mut midpoint = |dirs: &mut Vec<[f64; 3]>, a: u32, b: u32| -> u32 {
        let key = (a.min(b), a.max(b));
        *cache.entry(key).or_insert_with(|| {
            let (p, q) = (dirs[a as usize], dirs[b as usize]);
            dirs.push(normalize([p[0] + q[0], p[1] + q[1], p[2] + q[2]]));
            (dirs.len() - 1) as u32
        })
    };
    let mut out = Vec::with_capacity(triangles.len() * 4);
    for &[a, b, c] in triangles {
        let (ab, bc, ca) = (
            midpoint(&mut dirs, a, b),
            midpoint(&mut dirs, b, c),
            midpoint(&mut dirs, c, a),
        );
        out.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
    }
    (dirs, out)
}
