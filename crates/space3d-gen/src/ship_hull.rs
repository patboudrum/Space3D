//! Ship hull: a loft through chamfered-rectangle cross-sections, nose towards `+Z`, up is `+Y`.
//!
//! Every section is described by its half-width, so the left and right halves are mirror images
//! by construction (the ring uses `+x` and `-x` of the same number).

use glam::DVec3;
use space3d_mesh::{HalfEdgeMesh, MeshError};

use crate::rng::GenRng;

/// Silhouette family of the hull (the `hull` choice of the ship generator).
pub(crate) const HULLS: &[&str] = &["dart", "wedge", "brick", "hammer", "cigar"];

/// Largest chamfer fraction: keeps every section a true octagon.
const MAX_CHAMFER: f64 = 0.8;
/// Smallest relative size of a section, so no section collapses to a line.
const MIN_SIZE: f64 = 0.05;

/// Everything the hull needs from the parameters.
#[derive(Debug, Clone, Copy)]
pub(crate) struct HullParams<'a> {
    pub kind: &'a str,
    pub length: f64,
    /// Width / length.
    pub beam: f64,
    /// Height / width.
    pub depth: f64,
    pub sections: u64,
    pub chamfer: f64,
    /// 0 = needle nose, 1 = blunt.
    pub bluntness: f64,
    pub irregularity: f64,
}

/// One cross-section of the hull, in absolute units.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Section {
    /// Position along `Z`.
    pub z: f64,
    /// Half-width.
    pub hw: f64,
    /// Top and bottom `Y`.
    pub top: f64,
    pub bottom: f64,
    /// Chamfer fraction of the corners.
    pub chamfer: f64,
}

impl Section {
    fn lerp(&self, other: &Section, t: f64) -> Section {
        let mix = |a: f64, b: f64| a + (b - a) * t;
        Section {
            z: mix(self.z, other.z),
            hw: mix(self.hw, other.hw),
            top: mix(self.top, other.top),
            bottom: mix(self.bottom, other.bottom),
            chamfer: mix(self.chamfer, other.chamfer),
        }
    }

    /// The eight ring vertices, counter-clockwise seen from `+Z`.
    pub(crate) fn ring(&self) -> [DVec3; 8] {
        let k = self.chamfer;
        let (a, hw) = (self.hw * (1.0 - k), self.hw);
        // Corners are cut by the same fraction of the half-height on top and bottom.
        let (top, bottom, z) = (self.top, self.bottom, self.z);
        let d = k * (top - bottom) * 0.5;
        [
            DVec3::new(a, top, z),
            DVec3::new(-a, top, z),
            DVec3::new(-hw, top - d, z),
            DVec3::new(-hw, bottom + d, z),
            DVec3::new(-a, bottom, z),
            DVec3::new(a, bottom, z),
            DVec3::new(hw, bottom + d, z),
            DVec3::new(hw, top - d, z),
        ]
    }
}

/// The sampled hull: its sections from tail (`-Z`) to nose (`+Z`).
#[derive(Debug, Clone)]
pub(crate) struct Hull {
    pub sections: Vec<Section>,
}

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Relative `(width, height)` of a silhouette at `t` (0 = tail, 1 = nose), each in `0..=1`.
fn envelope(kind: &str, t: f64) -> (f64, f64) {
    match kind {
        "wedge" => (1.0 - 0.8 * t, 1.0 - 0.7 * t.powf(1.5)),
        "brick" => {
            let rise = 0.85 + 0.15 * smooth(0.0, 0.15, t);
            let tip = 1.0 - 0.6 * smooth(0.85, 1.0, t);
            (rise * tip, 0.9 + 0.1 * smooth(0.0, 0.2, t))
        }
        "hammer" => (
            0.35 + 0.2 * (1.0 - smooth(0.0, 0.25, t)) + 0.45 * smooth(0.6, 0.72, t),
            0.55 + 0.45 * smooth(0.55, 0.75, t),
        ),
        "cigar" => {
            let w = (std::f64::consts::PI * (0.1 + 0.8 * t)).sin().powf(0.7);
            (w, w * 0.9)
        }
        // "dart" and anything unexpected.
        _ => (
            (0.55 + 0.45 * smooth(0.0, 0.35, t)) * (1.0 - 0.85 * smooth(0.35, 1.0, t)),
            (0.7 + 0.3 * smooth(0.0, 0.3, t)) * (1.0 - 0.6 * smooth(0.4, 1.0, t)),
        ),
    }
}

impl Hull {
    /// Samples the hull. Each section draws from its own sub-stream, so section `i` is the same
    /// whatever the section count after it.
    pub fn new(p: &HullParams, rng: &GenRng) -> Hull {
        let n = p.sections.max(2);
        let half_width = p.beam * p.length * 0.5;
        let height = p.depth * p.beam * p.length;
        let tip_min = 0.04 + 0.56 * p.bluntness;
        let top_share = rng.fork("hull", 0).range(0.4, 0.62);
        let sections = (0..n)
            .map(|i| {
                let t = i as f64 / (n - 1) as f64;
                let mut r = rng.fork("section", i);
                let (mut w, mut h) = envelope(p.kind, t);
                let tip = tip_min * smooth(0.5, 1.0, t);
                (w, h) = (w.max(tip), h.max(tip));
                let lump = |r: &mut GenRng| 1.0 + p.irregularity * r.range(-0.12, 0.12);
                let (w, h) = (
                    (w * lump(&mut r)).max(MIN_SIZE),
                    (h * lump(&mut r)).max(MIN_SIZE),
                );
                Section {
                    z: (t - 0.5) * p.length,
                    hw: half_width * w,
                    top: height * h * top_share,
                    bottom: -height * h * (1.0 - top_share),
                    chamfer: (p.chamfer * r.range(0.8, 1.2)).clamp(0.0, MAX_CHAMFER),
                }
            })
            .collect();
        Hull { sections }
    }

    /// The hull cross-section at `t` in `0..=1` (linear between the sampled sections).
    pub fn at(&self, t: f64) -> Section {
        let last = self.sections.len() - 1;
        let x = t.clamp(0.0, 1.0) * last as f64;
        let i = (x.floor() as usize).min(last - 1);
        self.sections[i].lerp(&self.sections[i + 1], x - i as f64)
    }

    /// The closed hull mesh: side quads between consecutive rings plus two caps.
    pub fn mesh(&self) -> Result<HalfEdgeMesh, MeshError> {
        let rings: Vec<[DVec3; 8]> = self.sections.iter().map(Section::ring).collect();
        let positions: Vec<DVec3> = rings.iter().flatten().copied().collect();
        let at = |ring: usize, j: usize| (ring * 8 + j % 8) as u32;
        let mut faces: Vec<Vec<u32>> = Vec::new();
        for i in 0..rings.len() - 1 {
            for j in 0..8 {
                faces.push(vec![at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)]);
            }
        }
        let last = rings.len() - 1;
        faces.push((0..8).map(|j| at(last, j)).collect());
        faces.push((0..8).rev().map(|j| at(0, j)).collect());
        HalfEdgeMesh::from_polygons(&positions, &faces)
    }
}
