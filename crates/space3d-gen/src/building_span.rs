//! Building kinds that span a gap: the arcade of arches and the bridge.

use std::f64::consts::PI;

use glam::{DMat4, DVec3};
use space3d_mesh::primitives::cuboid;
use space3d_mesh::{HalfEdgeMesh, MeshError};

use crate::building::Spec;
use crate::building_facade::{Face, beacon, box_sides, frustum, trim, windows};
use crate::parts::MeshBuilder;
use crate::rng::GenRng;

/// Segments of one arch.
const ARCH_SEGMENTS: usize = 12;

fn at(x: f64, y: f64, z: f64) -> DMat4 {
    DMat4::from_translation(DVec3::new(x, y, z))
}

/// A half-elliptical ring in the XY plane, `depth` thick along Z, starting on the right at height
/// `spring` and ending on the left. The centreline has radii `(rx, ry)`; the band is `thickness`
/// wide and thins towards the crown by `taper`. Built from separate inner and outer ellipses so
/// the band never folds over itself.
fn arch_ring(
    (rx, ry): (f64, f64),
    thickness: f64,
    depth: f64,
    taper: f64,
    spring: f64,
) -> Result<HalfEdgeMesh, MeshError> {
    let mut positions = Vec::with_capacity(4 * (ARCH_SEGMENTS + 1));
    let h = depth * 0.5;
    for k in 0..=ARCH_SEGMENTS {
        let a = PI * k as f64 / ARCH_SEGMENTS as f64;
        let (c, s) = (a.cos(), a.sin());
        let half = thickness * (1.0 - taper * s) * 0.5;
        let inner = (c * (rx - half), spring + s * (ry - half));
        let outer = (c * (rx + half), spring + s * (ry + half));
        // 0 inner-front, 1 outer-front, 2 outer-back, 3 inner-back.
        positions.push(DVec3::new(inner.0, inner.1, h));
        positions.push(DVec3::new(outer.0, outer.1, h));
        positions.push(DVec3::new(outer.0, outer.1, -h));
        positions.push(DVec3::new(inner.0, inner.1, -h));
    }
    let mut faces: Vec<Vec<u32>> = Vec::new();
    for k in 0..ARCH_SEGMENTS as u32 {
        let (a, b) = (4 * k, 4 * k + 4);
        faces.push(vec![a, a + 1, b + 1, b]); // front (+Z)
        faces.push(vec![a + 3, b + 3, b + 2, a + 2]); // back (-Z)
        faces.push(vec![a + 1, a + 2, b + 2, b + 1]); // outer
        faces.push(vec![a, b, b + 3, a + 3]); // inner
    }
    let last = 4 * ARCH_SEGMENTS as u32;
    faces.push(vec![0, 3, 2, 1]); // right end, resting on its pillar
    faces.push(vec![last, last + 1, last + 2, last + 3]); // left end
    HalfEdgeMesh::from_polygons(&positions, &faces)
}

/// An arcade of `modules` arches of clear span `width` on `modules + 1` pillars, `height` tall.
/// Pillars carry windows and cornices (probability `bands`); each arch gets a keystone beacon.
pub(crate) fn arch(b: &mut MeshBuilder, s: &Spec, rng: &GenRng) -> Result<(), MeshError> {
    let m = s.modules as usize;
    let thickness = (s.width * 0.25).clamp(1.0, 6.0).min(s.height * 0.18);
    let depth = thickness * 1.5;
    let pillar_h = s.height * 0.5;
    let rx = (s.width + thickness) * 0.5;
    // The crown is thinner by `taper`; its top edge reaches exactly `height`.
    let crown_half = thickness * (1.0 - s.taper) * 0.5;
    let ry = (s.height * 0.5 - crown_half).max(thickness);
    let pitch = 2.0 * rx;
    let x_of = |j: f64| (j - m as f64 * 0.5) * pitch;
    let pillar = cuboid(DVec3::new(thickness, pillar_h, depth))?;
    let ring = arch_ring((rx, ry), thickness, depth, s.taper, pillar_h)?;
    let mut faces = Vec::new();
    for j in 0..=m {
        let x = x_of(j as f64);
        b.push(&pillar, at(x, pillar_h * 0.5, 0.0));
        faces.extend(box_sides(
            DVec3::new(x, pillar_h * 0.5, 0.0),
            DVec3::new(thickness, pillar_h, depth),
        ));
        if rng.fork("cornice", j as u64).chance(s.bands) {
            let size = DVec3::new(thickness * 1.3, 0.4, depth * 1.3);
            trim(b, DVec3::new(x, pillar_h - 0.2, 0.0), size)?;
        }
    }
    for j in 0..m {
        let cx = x_of(j as f64 + 0.5);
        b.push(&ring, at(cx, 0.0, 0.0));
        if s.beacons {
            let crown = pillar_h + ry + crown_half;
            beacon(b, DVec3::new(cx, crown, 0.0), (s.height * 0.012).max(0.3))?;
        }
    }
    windows(b, &faces, s.windows, rng)
}

/// A deck `modules × width` long on `modules + 1` tapered piers, `height` above the ground, with
/// rails (probability `bands`), a lit lamp strip along both deck sides and pier-top beacons.
/// `irregularity` varies the pier thickness.
pub(crate) fn bridge(b: &mut MeshBuilder, s: &Spec, rng: &GenRng) -> Result<(), MeshError> {
    let m = s.modules as usize;
    let len = s.width * m as f64;
    let deck_w = (s.width * 0.4).clamp(2.0, 12.0);
    let deck_t = (s.height * 0.04).clamp(0.5, 3.0);
    let pier_h = s.height - deck_t;
    b.push(
        &cuboid(DVec3::new(len, deck_t, deck_w))?,
        at(0.0, pier_h + deck_t * 0.5, 0.0),
    );
    let px = (s.width * 0.18).max(1.0);
    let pz = deck_w * 0.7;
    let keep = 1.0 - s.taper;
    for j in 0..=m {
        let fat = 1.0 + 0.3 * s.irregularity * (rng.fork("pier", j as u64).unit() - 0.5);
        let (bx, bz) = (px * fat, pz * fat);
        let x =
            (-len * 0.5 + s.width * j as f64).clamp(-len * 0.5 + bx * 0.5, len * 0.5 - bx * 0.5);
        b.push(
            &frustum((bx, bz), (bx * keep, bz * keep), pier_h)?,
            at(x, pier_h * 0.5, 0.0),
        );
        if s.beacons {
            let z = deck_w * 0.5 - 0.15;
            for side in [-1.0, 1.0] {
                beacon(b, DVec3::new(x, s.height, side * z), 0.3)?;
            }
        }
    }
    if s.bands > 0.15 {
        for side in [-1.0, 1.0] {
            let z = side * (deck_w * 0.5 - 0.1);
            trim(
                b,
                DVec3::new(0.0, s.height + 0.25, z),
                DVec3::new(len, 0.5, 0.2),
            )?;
        }
    }
    let deck_mid = pier_h + deck_t * 0.5;
    let strip = |normal: DVec3| Face {
        centre: DVec3::new(0.0, deck_mid, 0.0) + normal * (deck_w * 0.5),
        normal,
        width: len,
        height: deck_t,
    };
    windows(b, &[strip(DVec3::Z), strip(DVec3::NEG_Z)], s.windows, rng)
}
