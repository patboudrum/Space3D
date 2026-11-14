//! Emissive triangles as light sources: a list the shader picks from by power.
//!
//! A triangle whose material emits is sampled explicitly (a point chosen uniformly on it) and
//! also found by rays that hit it; the shader weighs both strategies against each other (MIS).
//! To do so it must know, from a hit triangle, its probability of being picked: the triangle's
//! `e1.w` holds its 1-based position in this list (0 = not listed, plain emission).

use crate::bvh::Tri;
use crate::material::PtMaterial;

/// Most emissive triangles listed (the strongest ones; the rest still glow, unsampled).
pub(crate) const MAX_EMITTERS: usize = 1 << 20;

/// The list and the per-triangle tags.
#[derive(Debug, Default)]
pub(crate) struct Emitters {
    /// 16 bytes each: triangle index, cumulative probability, probability, area.
    pub bytes: Vec<u8>,
    /// For every triangle: 1-based position in the list, or 0.
    pub tags: Vec<u32>,
    /// Entries in the list.
    pub count: u32,
}

fn emission(palette: &[PtMaterial], index: u32) -> [f32; 3] {
    match index {
        0 => [0.0; 3],
        i => palette
            .get(i as usize - 1)
            .map_or([0.0; 3], PtMaterial::mean_emission),
    }
}

fn area(t: &Tri) -> f32 {
    let [a, b] = [t.e1, t.e2].map(glam::Vec3::from);
    0.5 * a.cross(b).length()
}

/// Lists the emissive triangles of `tris` (BVH order), sorted by power.
pub(crate) fn build(tris: &[Tri], palette: &[PtMaterial]) -> Emitters {
    let mut found: Vec<(u32, f32, f32)> = Vec::new(); // (triangle, area, power)
    for (i, t) in tris.iter().enumerate() {
        let [r, g, b] = emission(palette, t.material);
        let power = (r.max(0.0) + g.max(0.0) + b.max(0.0)) * area(t);
        if power.is_finite() && power > 0.0 {
            found.push((i as u32, area(t), power));
        }
    }
    // Strongest first (index breaks ties: the list never depends on the sort's stability).
    found.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
    found.truncate(MAX_EMITTERS);
    let total: f32 = found.iter().map(|f| f.2).sum();
    let mut tags = vec![0u32; tris.len()];
    let mut bytes = Vec::with_capacity(found.len() * 16);
    let mut run = 0.0;
    for (k, &(tri, area, power)) in found.iter().enumerate() {
        tags[tri as usize] = k as u32 + 1;
        let pick = power / total;
        run += pick;
        let cdf = if k + 1 == found.len() { 1.0 } else { run };
        bytes.extend(tri.to_le_bytes());
        bytes.extend(cdf.to_le_bytes());
        bytes.extend(pick.to_le_bytes());
        bytes.extend(area.to_le_bytes());
    }
    Emitters {
        bytes,
        tags,
        count: found.len() as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tri(scale: f32, material: u32) -> Tri {
        Tri {
            v0: [0.0; 3],
            e1: [scale, 0.0, 0.0],
            e2: [0.0, scale, 0.0],
            material,
            uv: [[0.0; 2]; 3],
        }
    }

    fn glow(strength: f32) -> PtMaterial {
        PtMaterial {
            emission: [strength; 3],
            ..PtMaterial::DEFAULT
        }
    }

    #[test]
    fn only_glowing_triangles_are_listed_by_power() {
        let palette = [glow(1.0), PtMaterial::DEFAULT, glow(3.0)];
        let tris = [
            tri(1.0, 1),
            tri(1.0, 2),
            tri(1.0, 3),
            tri(1.0, 0),
            tri(2.0, 1),
        ];
        let e = build(&tris, &palette);
        assert_eq!(e.count, 3);
        // Powers (summed emission x area): tri 4 = 6, tri 2 = 4.5, tri 0 = 1.5.
        assert_eq!(e.tags, [3, 0, 2, 0, 1]);
        assert_eq!(e.bytes.len(), 48);
        let field = |k: usize, f: usize| {
            let at = k * 16 + f * 4;
            f32::from_le_bytes(e.bytes[at..at + 4].try_into().unwrap())
        };
        // Fields: 1 = cumulative probability, 2 = probability.
        assert!((field(0, 2) - 0.5).abs() < 1e-6);
        assert!((field(1, 2) - 0.375).abs() < 1e-6);
        assert!((field(0, 2) + field(1, 2) + field(2, 2) - 1.0).abs() < 1e-6);
        assert_eq!(field(2, 1), 1.0);
    }

    #[test]
    fn nothing_glows_nothing_is_listed() {
        let e = build(&[tri(1.0, 0), tri(1.0, 1)], &[PtMaterial::DEFAULT]);
        assert_eq!((e.count, e.bytes.len()), (0, 0));
        assert_eq!(e.tags, [0, 0]);
    }
}
