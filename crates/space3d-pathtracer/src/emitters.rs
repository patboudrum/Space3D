//! Emissive triangles as light sources: a list the shader picks from by power.
//!
//! A triangle whose material emits is sampled explicitly (a point chosen uniformly on it) and
//! also found by rays that hit it; the shader weighs both strategies against each other (MIS).
//! To do so it must know, from a hit triangle, its probability of being picked.
//!
//! Instances share their triangles, so the list has one entry per *instance* of each glowing
//! triangle: an entry names the instance (to move the triangle into the world) and the
//! triangle. A glowing triangle's `e1.w` is its 1-based rank among the glowing triangles of its
//! tree (0 = not listed, plain emission); an instance's emitters follow each other in rank
//! order from its base, so the entry of a hit is `base - 1 + rank` (1-based).

use std::ops::Range;

use glam::Mat3;

use crate::bvh::Tri;
use crate::material::PtMaterial;

/// Most emissive triangles listed (the strongest ones; the rest still glow, unsampled).
pub(crate) const MAX_EMITTERS: usize = 1 << 20;

/// The list and the numbers the shader needs to find an entry from a hit.
#[derive(Debug, Default)]
pub(crate) struct Emitters {
    /// 32 bytes each: instance, triangle (global), cumulative probability, probability, world
    /// area, three words of padding.
    pub bytes: Vec<u8>,
    /// For every triangle: 1-based rank among the glowing triangles of its tree, or 0.
    pub ranks: Vec<u32>,
    /// For every instance: 1 + the position of its first entry in the list, or 0 (none).
    pub bases: Vec<u32>,
    /// Entries in the list.
    pub count: u32,
}

fn emission(palette: &[PtMaterial], index: u32) -> f32 {
    let [r, g, b] = match index {
        0 => [0.0; 3],
        i => palette
            .get(i as usize - 1)
            .map_or([0.0; 3], PtMaterial::mean_emission),
    };
    let sum = r.max(0.0) + g.max(0.0) + b.max(0.0);
    if sum.is_finite() { sum } else { 0.0 }
}

/// Area of `t` after its edges go through `linear`.
fn area(t: &Tri, linear: &Mat3) -> f32 {
    let [a, b] = [t.e1, t.e2].map(|e| *linear * glam::Vec3::from(e));
    0.5 * a.cross(b).length()
}

/// Lists the glowing triangles of every instance. `trees` are the triangle ranges of the
/// bottom-level trees in `tris`, `instances` the `(tree, linear part of the matrix)` of each
/// instance. A tree's glowing triangles are ranked in order; an instance whose triangles would
/// overflow [`MAX_EMITTERS`] still glows but is not sampled explicitly.
pub(crate) fn build(
    tris: &[Tri],
    trees: &[Range<usize>],
    instances: &[(usize, Mat3)],
    palette: &[PtMaterial],
) -> Emitters {
    let mut ranks = vec![0u32; tris.len()];
    // Per tree: its glowing triangles (global index, summed emission), in order.
    let glowing: Vec<Vec<(usize, f32)>> = trees
        .iter()
        .map(|range| {
            let list: Vec<_> = range
                .clone()
                .filter_map(|i| {
                    let e = emission(palette, tris[i].material);
                    (e > 0.0).then_some((i, e))
                })
                .collect();
            for (rank, &(i, _)) in list.iter().enumerate() {
                ranks[i] = rank as u32 + 1;
            }
            list
        })
        .collect();
    let mut bases = vec![0u32; instances.len()];
    let mut found: Vec<(u32, u32, f32, f32)> = Vec::new(); // instance, triangle, area, power
    for (k, (tree, linear)) in instances.iter().enumerate() {
        let list = &glowing[*tree];
        if list.is_empty() || found.len() + list.len() > MAX_EMITTERS {
            continue;
        }
        bases[k] = found.len() as u32 + 1;
        for &(i, strength) in list {
            let a = area(&tris[i], linear);
            // A degenerate placement keeps its slot (ranks stay contiguous) but is never picked.
            let (a, power) = if a.is_finite() && a > 0.0 {
                (a, strength * a)
            } else {
                (1.0, 0.0)
            };
            found.push((k as u32, i as u32, a, power));
        }
    }
    let total: f32 = found.iter().map(|f| f.3).sum();
    if !(total.is_finite() && total > 0.0) {
        return Emitters {
            ranks: vec![0; tris.len()],
            bases: vec![0; instances.len()],
            ..Emitters::default()
        };
    }
    let mut bytes = Vec::with_capacity(found.len() * 32);
    let mut run = 0.0;
    for (n, &(inst, tri, area, power)) in found.iter().enumerate() {
        let pick = power / total;
        run += pick;
        let cdf = if n + 1 == found.len() { 1.0 } else { run };
        bytes.extend(inst.to_le_bytes());
        bytes.extend(tri.to_le_bytes());
        bytes.extend(cdf.to_le_bytes());
        bytes.extend(pick.to_le_bytes());
        bytes.extend(area.to_le_bytes());
        bytes.extend([0u8; 12]);
    }
    Emitters {
        bytes,
        ranks,
        bases,
        count: found.len() as u32,
    }
}

#[cfg(test)]
#[allow(clippy::single_range_in_vec_init)] // a list of one tree's triangle range is what is meant
mod tests {
    use super::*;

    fn tri(scale: f32, material: u32) -> Tri {
        Tri {
            v0: [0.0; 3],
            e1: [scale, 0.0, 0.0],
            e2: [0.0, scale, 0.0],
            material,
            uv: [[0.0; 2]; 3],
            normals: [0; 3],
            id: 0,
        }
    }

    fn glow(strength: f32) -> PtMaterial {
        PtMaterial {
            emission: [strength; 3],
            ..PtMaterial::DEFAULT
        }
    }

    fn field(e: &Emitters, k: usize, f: usize) -> f32 {
        let at = k * 32 + f * 4;
        f32::from_le_bytes(e.bytes[at..at + 4].try_into().unwrap())
    }

    #[test]
    fn glowing_triangles_are_ranked_and_listed_by_power() {
        let palette = [glow(1.0), PtMaterial::DEFAULT, glow(3.0)];
        let tris = [
            tri(1.0, 1),
            tri(1.0, 2),
            tri(1.0, 3),
            tri(1.0, 0),
            tri(2.0, 1),
        ];
        let e = build(&tris, &[0..5], &[(0, Mat3::IDENTITY)], &palette);
        assert_eq!(e.count, 3);
        assert_eq!(e.ranks, [1, 0, 2, 0, 3]);
        assert_eq!(e.bases, [1]);
        assert_eq!(e.bytes.len(), 96);
        // Powers (summed emission x area): 1.5, 4.5, 6 of 12.
        assert!((field(&e, 0, 3) - 0.125).abs() < 1e-6);
        assert!((field(&e, 1, 3) - 0.375).abs() < 1e-6);
        assert!((field(&e, 2, 3) - 0.5).abs() < 1e-6);
        assert_eq!(field(&e, 2, 2), 1.0);
    }

    #[test]
    fn instances_list_their_own_scaled_areas() {
        let palette = [glow(1.0)];
        let tris = [tri(1.0, 0), tri(1.0, 1)]; // tree 0: dark; tree 1: one glowing triangle
        let instances = [
            (0, Mat3::IDENTITY),
            (1, Mat3::IDENTITY),
            (1, Mat3::from_diagonal(glam::Vec3::new(2.0, 3.0, 1.0))),
        ];
        let e = build(&tris, &[0..1, 1..2], &instances, &palette);
        assert_eq!(
            (e.count, e.ranks.as_slice(), e.bases.as_slice()),
            (2, &[0, 1][..], &[0, 1, 2][..])
        );
        // Areas 0.5 and 3; powers 1.5 and 9 (summed rgb); the entries name their instance.
        assert_eq!(
            (field(&e, 0, 0).to_bits(), field(&e, 1, 0).to_bits()),
            (1, 2)
        );
        assert!((field(&e, 0, 4) - 0.5).abs() < 1e-6);
        assert!((field(&e, 1, 4) - 3.0).abs() < 1e-6);
        assert!((field(&e, 0, 3) - 1.5 / 10.5).abs() < 1e-6);
    }

    #[test]
    fn nothing_glows_nothing_is_listed() {
        let e = build(
            &[tri(1.0, 0), tri(1.0, 1)],
            &[0..2],
            &[(0, Mat3::IDENTITY)],
            &[PtMaterial::DEFAULT],
        );
        assert_eq!((e.count, e.bytes.len()), (0, 0));
        assert_eq!((e.ranks, e.bases), (vec![0, 0], vec![0]));
    }
}
