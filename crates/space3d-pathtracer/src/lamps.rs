//! The analytic lights as the shader takes them: a flat array of at most [`MAX_LIGHTS`] (tried
//! one after the other, or one picked by importance when there are many), or, with more, the
//! suns in the array and the point and area lamps in a light tree.
//!
//! The tree is the one of the glowing triangles ([`crate::lighttree`], same node layout and
//! the same importance in the shader), built over the lamps. It is appended to the emitter
//! buffer, after the emissive tree (no binding of its own: the eight storage buffers every
//! device offers are all taken): first its `2m - 1` nodes, then the `m` lamp records, in the
//! order of the leaves, each a [`LightRecord`] written over the 64 bytes of a node (the shader
//! reads it back as a `Light`). The leaf of lamp `k` is node `m - 1 + k`, so no index is stored.

use std::f32::consts::PI;

use glam::Vec3;

use crate::lighttree::{self, Leaf};
use crate::scene::{MAX_LIGHTS, PtCamera, PtLight};
use crate::upload::{LIGHTS_SIZE, LightRecord, bytes, light_record};

/// Kind of a sun in a [`LightRecord`] (`place.w`).
const SUN: f32 = 0.0;

/// Smallest radius of a point lamp (as the shader's `lamp`).
const MIN_RADIUS: f32 = 0.01;

/// What `Render::begin` uploads for the lights.
#[derive(Debug, Default)]
pub(crate) struct Lamps {
    /// The uniform array, always whole ([`LIGHTS_SIZE`] bytes).
    pub flat: Vec<u8>,
    /// Lights in `flat`.
    pub flat_count: u32,
    /// The lamp tree then the lamp records, to append to the emitter buffer (empty: no tree).
    pub tree: Vec<u8>,
    /// Lamps in the tree.
    pub tree_count: u32,
}

/// The tree leaf of a point or area lamp: its box, its flux (what `lamp_importance` weighs,
/// far away, for a ball and for a rectangle alike) and the cone of its emission (a ball shines
/// everywhere; a rectangle only on one side, which the two-sided cone over-estimates).
fn leaf(r: &LightRecord) -> Leaf {
    let place = Vec3::new(r[0], r[1], r[2]);
    let power = r[4].max(0.0) + r[5].max(0.0) + r[6].max(0.0);
    let (half, axis, cos_o) = if r[3] < 1.5 {
        (Vec3::splat(r[7].max(MIN_RADIUS)), Vec3::Y, 0.0)
    } else {
        let shine = Vec3::new(r[8], r[9], r[10]);
        let wx = Vec3::new(r[12], r[13], r[14]);
        let wy = (-shine).cross(wx);
        (0.5 * (wx.abs() * r[7] + wy.abs() * r[11]), shine, 1.0)
    };
    Leaf {
        lo: (place - half).to_array(),
        hi: (place + half).to_array(),
        flux: PI * power,
        inst: 0,
        tri: 0,
        area: 1.0,
        axis: axis.to_array(),
        cos_o,
    }
}

fn flat(records: &[LightRecord]) -> (Vec<u8>, u32) {
    let mut out: Vec<u8> = records.iter().flat_map(|r| bytes(r)).collect();
    let count = records.len() as u32;
    // A uniform array: always whole (`array<Light, 64>`), the unused lights are never read.
    out.resize(LIGHTS_SIZE, 0);
    (out, count)
}

/// Sorts the lights (positions relative to the camera): up to [`MAX_LIGHTS`] valid ones go in
/// the flat array; with more, the suns (the first [`MAX_LIGHTS`]) do and the lamps make a tree.
pub(crate) fn pack(lights: &[PtLight], camera: &PtCamera) -> Lamps {
    let records: Vec<LightRecord> = lights
        .iter()
        .filter_map(|l| light_record(l, camera))
        .collect();
    if records.len() <= MAX_LIGHTS {
        let (flat, flat_count) = flat(&records);
        return Lamps {
            flat,
            flat_count,
            ..Lamps::default()
        };
    }
    let (suns, lamps): (Vec<_>, Vec<_>) = records.into_iter().partition(|r| r[3] == SUN);
    let suns = &suns[..suns.len().min(MAX_LIGHTS)];
    let (flat, flat_count) = flat(suns);
    let leaves: Vec<Leaf> = lamps.iter().map(leaf).collect();
    let mut tree = lighttree::bytes(&lighttree::build(&leaves));
    tree.extend(lamps.iter().flat_map(|r| bytes(r)));
    Lamps {
        flat,
        flat_count,
        tree,
        tree_count: lamps.len() as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{DMat4, DVec3};
    use space3d_spacekit::{LightKind, LightParams};

    fn light(kind: LightKind, at: DVec3) -> PtLight {
        PtLight {
            light: LightParams::new(kind),
            world: DMat4::from_translation(at),
        }
    }

    fn camera() -> PtCamera {
        PtCamera::look_at(DVec3::ZERO, DVec3::NEG_Z, DVec3::Y, 1.0)
    }

    #[test]
    fn up_to_the_flat_limit_there_is_no_tree() {
        let lights = vec![light(LightKind::Point, DVec3::Y); MAX_LIGHTS];
        let l = pack(&lights, &camera());
        assert_eq!((l.flat_count, l.tree_count), (MAX_LIGHTS as u32, 0));
        assert_eq!(l.flat.len(), LIGHTS_SIZE);
        assert!(l.tree.is_empty());
    }

    #[test]
    fn beyond_it_the_suns_stay_flat_and_the_lamps_make_a_tree() {
        let mut lights = vec![light(LightKind::Sun, DVec3::ZERO); 3];
        for k in 0..70 {
            let kind = if k % 2 == 0 {
                LightKind::Point
            } else {
                LightKind::Area
            };
            lights.push(light(kind, DVec3::new(f64::from(k), 1.0, 0.0)));
        }
        let l = pack(&lights, &camera());
        assert_eq!((l.flat_count, l.tree_count), (3, 70));
        // 2m - 1 nodes then m records, 64 bytes each.
        assert_eq!(l.tree.len(), (2 * 70 - 1 + 70) * 64);
        // The last 70 slots hold the records in order: the first one's place.x is 0, the
        // last one's 69.
        let at = |k: usize, f: usize| {
            let o = (2 * 70 - 1 + k) * 64 + f * 4;
            f32::from_le_bytes(l.tree[o..o + 4].try_into().unwrap())
        };
        assert_eq!((at(0, 0), at(69, 0)), (0.0, 69.0));
        assert_eq!((at(0, 3), at(1, 3)), (1.0, 2.0)); // kinds
    }

    #[test]
    fn more_suns_than_the_flat_limit_are_cut() {
        let mut lights = vec![light(LightKind::Sun, DVec3::ZERO); MAX_LIGHTS + 5];
        lights.push(light(LightKind::Point, DVec3::Y));
        let l = pack(&lights, &camera());
        assert_eq!((l.flat_count, l.tree_count), (MAX_LIGHTS as u32, 1));
    }
}
