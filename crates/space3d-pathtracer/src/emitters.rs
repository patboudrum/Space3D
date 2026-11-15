//! Emissive triangles as light sources: the leaves of the light tree the shader walks.
//!
//! A triangle whose material emits is sampled explicitly (picked through the tree of
//! [`crate::lighttree`], then a point chosen uniformly on it) and also found by rays that hit
//! it; the shader weighs both strategies against each other (MIS). To do so it must know, from
//! a hit triangle, its leaf in the tree.
//!
//! Instances share their triangles, so the list has one entry per *instance* of each glowing
//! triangle: an entry names the instance (to move the triangle into the world) and the
//! triangle. A glowing triangle's `e1.w` is its 1-based rank among the glowing triangles of its
//! tree (0 = not listed, plain emission); an instance's emitters follow each other in rank
//! order from its base, so the entry of a hit is `base - 1 + rank` (1-based).

use std::ops::Range;

use glam::{Mat3, Mat4, Vec3};

use crate::bvh::Tri;
use crate::lighttree::{self, Leaf};
use crate::material::PtMaterial;

/// Most emissive triangles listed (the strongest ones; the rest still glow, unsampled).
pub(crate) const MAX_EMITTERS: usize = 1 << 20;

/// The tree and the numbers the shader needs to find an entry from a hit.
#[derive(Debug, Default)]
pub(crate) struct Emitters {
    /// The light tree's nodes ([`lighttree::NODE_BYTES`] each): `2 * count - 1` of them, the
    /// leaf of entry `k` being node `count - 1 + k`.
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

/// Lists the glowing triangles of every instance and builds the light tree over them. `trees`
/// are the triangle ranges of the bottom-level trees in `tris`, `instances` the `(tree, matrix)`
/// of each instance. A tree's glowing triangles are ranked in order; an instance whose triangles would
/// overflow [`MAX_EMITTERS`] still glows but is not sampled explicitly.
pub(crate) fn build(
    tris: &[Tri],
    trees: &[Range<usize>],
    instances: &[(usize, Mat4)],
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
    let mut found: Vec<Leaf> = Vec::new();
    for (k, (tree, matrix)) in instances.iter().enumerate() {
        let linear = Mat3::from_mat4(*matrix);
        let list = &glowing[*tree];
        if list.is_empty() || found.len() + list.len() > MAX_EMITTERS {
            continue;
        }
        bases[k] = found.len() as u32 + 1;
        for &(i, strength) in list {
            let t = &tris[i];
            let corners = [Vec3::ZERO, t.e1.into(), t.e2.into()]
                .map(|e| matrix.transform_point3(Vec3::from(t.v0) + e));
            let (lo, hi) = corners.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), c| {
                (lo.min(*c), hi.max(*c))
            });
            let a = area(t, &linear);
            // A degenerate placement keeps its slot (ranks stay contiguous) but is never picked.
            let (a, flux) = if a.is_finite() && a > 0.0 && lo.is_finite() && hi.is_finite() {
                (a, strength * a)
            } else {
                (1.0, 0.0)
            };
            let (lo, hi) = if flux > 0.0 {
                (lo, hi)
            } else {
                (Vec3::ZERO, Vec3::ZERO)
            };
            let axis = (linear * Vec3::from(t.e1))
                .cross(linear * Vec3::from(t.e2))
                .try_normalize()
                .unwrap_or(Vec3::Y);
            found.push(Leaf {
                lo: lo.to_array(),
                hi: hi.to_array(),
                flux,
                inst: k as u32,
                tri: i as u32,
                area: a,
                axis: axis.to_array(),
                cos_o: 1.0,
            });
        }
    }
    let total: f32 = found.iter().map(|f| f.flux).sum();
    if !(total.is_finite() && total > 0.0) {
        return Emitters {
            ranks: vec![0; tris.len()],
            bases: vec![0; instances.len()],
            ..Emitters::default()
        };
    }
    Emitters {
        bytes: lighttree::bytes(&lighttree::build(&found)),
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

    /// Word `f` of node `k`.
    fn word(e: &Emitters, k: usize, f: usize) -> u32 {
        let at = k * lighttree::NODE_BYTES + f * 4;
        u32::from_le_bytes(e.bytes[at..at + 4].try_into().unwrap())
    }

    fn field(e: &Emitters, k: usize, f: usize) -> f32 {
        f32::from_bits(word(e, k, f))
    }

    /// Words of a leaf: flux 3, instance 8, triangle 9, area 10.
    const FLUX: usize = 3;

    #[test]
    fn glowing_triangles_are_ranked_and_become_the_leaves_of_the_tree() {
        let palette = [glow(1.0), PtMaterial::DEFAULT, glow(3.0)];
        let tris = [
            tri(1.0, 1),
            tri(1.0, 2),
            tri(1.0, 3),
            tri(1.0, 0),
            tri(2.0, 1),
        ];
        let e = build(&tris, &[0..5], &[(0, Mat4::IDENTITY)], &palette);
        assert_eq!(e.count, 3);
        assert_eq!(e.ranks, [1, 0, 2, 0, 3]);
        assert_eq!(e.bases, [1]);
        assert_eq!(e.bytes.len(), 5 * lighttree::NODE_BYTES);
        // Fluxes (summed emission x area): 1.5, 4.5, 6; the leaves follow the inner nodes.
        let leaf = |k: usize| 2 + k;
        assert!((field(&e, leaf(0), FLUX) - 1.5).abs() < 1e-6);
        assert!((field(&e, leaf(1), FLUX) - 4.5).abs() < 1e-6);
        assert!((field(&e, leaf(2), FLUX) - 6.0).abs() < 1e-6);
        assert!((field(&e, 0, FLUX) - 12.0).abs() < 1e-5);
    }

    #[test]
    fn instances_list_their_own_scaled_and_moved_leaves() {
        let palette = [glow(1.0)];
        let tris = [tri(1.0, 0), tri(1.0, 1)]; // tree 0: dark; tree 1: one glowing triangle
        let instances = [
            (0, Mat4::IDENTITY),
            (1, Mat4::IDENTITY),
            (
                1,
                Mat4::from_translation(Vec3::new(10.0, 0.0, 0.0))
                    * Mat4::from_scale(Vec3::new(2.0, 3.0, 1.0)),
            ),
        ];
        let e = build(&tris, &[0..1, 1..2], &instances, &palette);
        assert_eq!(
            (e.count, e.ranks.as_slice(), e.bases.as_slice()),
            (2, &[0, 1][..], &[0, 1, 2][..])
        );
        // Areas 0.5 and 3; the leaves name their instance and the world box of their triangle.
        let leaf = |k: usize| 1 + k;
        assert_eq!((word(&e, leaf(0), 8), word(&e, leaf(1), 8)), (1, 2));
        assert!((field(&e, leaf(0), 10) - 0.5).abs() < 1e-6);
        assert!((field(&e, leaf(1), 10) - 3.0).abs() < 1e-6);
        assert_eq!(field(&e, leaf(1), 0), 10.0);
        assert_eq!(field(&e, leaf(1), 4), 12.0);
        assert_eq!(field(&e, leaf(1), 5), 3.0);
        assert!((field(&e, 0, FLUX) - 10.5).abs() < 1e-5);
    }

    #[test]
    fn nothing_glows_nothing_is_listed() {
        let e = build(
            &[tri(1.0, 0), tri(1.0, 1)],
            &[0..2],
            &[(0, Mat4::IDENTITY)],
            &[PtMaterial::DEFAULT],
        );
        assert_eq!((e.count, e.bytes.len()), (0, 0));
        assert_eq!((e.ranks, e.bases), (vec![0, 0], vec![0]));
    }
}
