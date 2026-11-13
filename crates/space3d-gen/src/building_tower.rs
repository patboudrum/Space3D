//! Building kinds made of stacked or gridded boxes: the setback tower and the modular blocks.

use glam::{DMat4, DVec3};
use space3d_mesh::MeshError;
use space3d_mesh::primitives::{cone, cuboid};

use crate::building::Spec;
use crate::building_facade::{antenna, beacon, box_sides, trim, windows};
use crate::parts::MeshBuilder;
use crate::rng::GenRng;

fn at(x: f64, y: f64, z: f64) -> DMat4 {
    DMat4::from_translation(DVec3::new(x, y, z))
}

/// A podium and `modules` tiers that shrink by `taper` each (with optional off-centre setbacks),
/// trim bands at tier tops, lit windows and, with beacons, a spire.
pub(crate) fn tower(b: &mut MeshBuilder, s: &Spec, rng: &GenRng) -> Result<(), MeshError> {
    let spire = if s.beacons { s.height * 0.12 } else { 0.0 };
    let podium = (s.height * 0.05).clamp(0.5, 2.5);
    let weights: Vec<f64> = (0..s.modules)
        .map(|i| {
            rng.fork("tier-height", i)
                .range(1.0 - 0.4 * s.irregularity, 1.0 + 0.4 * s.irregularity)
        })
        .collect();
    let unit = (s.height - spire - podium) / weights.iter().sum::<f64>();
    b.push(
        &cuboid(DVec3::new(s.width * 1.5, podium, s.width * 1.5))?,
        at(0.0, podium * 0.5, 0.0),
    );
    let (mut y, mut centre, mut prev) = (podium, (0.0, 0.0), (s.width, s.width));
    let mut faces = Vec::new();
    for (i, weight) in weights.iter().enumerate() {
        let mut r = rng.fork("tier", i as u64);
        let w = s.width * (1.0 - s.taper).powi(i as i32);
        let size = (w, w * (1.0 - 0.3 * s.irregularity * r.unit()));
        let (jx, jz, band) = (r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.chance(s.bands));
        if i > 0 {
            // Stay inside the tier below.
            centre.0 += jx * s.irregularity * (prev.0 - size.0).max(0.0) * 0.5;
            centre.1 += jz * s.irregularity * (prev.1 - size.1).max(0.0) * 0.5;
        }
        let h = weight * unit;
        let mid = DVec3::new(centre.0, y + h * 0.5, centre.1);
        b.push(
            &cuboid(DVec3::new(size.0, h, size.1))?,
            DMat4::from_translation(mid),
        );
        faces.extend(box_sides(mid, DVec3::new(size.0, h, size.1)));
        if band && h > 1.0 {
            let ring = DVec3::new(size.0 + 0.3, 0.3, size.1 + 0.3);
            trim(b, DVec3::new(centre.0, y + h - 0.15, centre.1), ring)?;
        }
        y += h;
        prev = size;
    }
    windows(b, &faces, s.windows, rng)?;
    if s.beacons {
        let radius = prev.0.min(prev.1) * 0.12;
        b.push(
            &cone(radius, spire, 8)?,
            at(centre.0, y + spire * 0.5, centre.1),
        );
        beacon(
            b,
            DVec3::new(centre.0, y + spire, centre.1),
            (s.height * 0.01).max(0.3),
        )?;
    }
    Ok(())
}

/// One block of the grid, or none.
#[derive(Clone, Copy)]
struct Block {
    x: f64,
    z: f64,
    w: f64,
    d: f64,
    h: f64,
}

/// A `modules` × `modules` grid of blocks of varying height, some cells left empty, with sky
/// bridges between neighbours (probability `bands`), lit windows and rooftop antennas.
pub(crate) fn blocks(b: &mut MeshBuilder, s: &Spec, rng: &GenRng) -> Result<(), MeshError> {
    let n = s.modules as usize;
    let pitch = s.width * 1.25;
    let mut grid: Vec<Option<Block>> = Vec::with_capacity(n * n);
    let mut faces = Vec::new();
    for ix in 0..n {
        for iz in 0..n {
            let mut r = rng.fork("block", (ix * n + iz) as u64);
            let [empty, fw, fd, fh, mast] = [r.unit(), r.unit(), r.unit(), r.unit(), r.unit()];
            if (ix, iz) != (0, 0) && empty < 0.25 * s.irregularity {
                grid.push(None);
                continue;
            }
            let block = Block {
                x: (ix as f64 - (n - 1) as f64 * 0.5) * pitch,
                z: (iz as f64 - (n - 1) as f64 * 0.5) * pitch,
                w: s.width * (1.0 - 0.3 * s.irregularity * fw),
                d: s.width * (1.0 - 0.3 * s.irregularity * fd),
                h: s.height * (1.0 - 0.75 * s.irregularity * fh),
            };
            let size = DVec3::new(block.w, block.h, block.d);
            b.push(&cuboid(size)?, at(block.x, block.h * 0.5, block.z));
            faces.extend(box_sides(DVec3::new(block.x, block.h * 0.5, block.z), size));
            if s.beacons && mast < 0.4 {
                let base = DVec3::new(block.x, block.h, block.z);
                antenna(b, base, (s.height * 0.12).max(1.0), 0.2)?;
            }
            grid.push(Some(block));
        }
    }
    for ix in 0..n {
        for iz in 0..n {
            for (k, (jx, jz)) in [(1, 0), (0, 1)].into_iter().enumerate() {
                if ix + jx >= n || iz + jz >= n {
                    continue;
                }
                let (Some(a), Some(c)) = (grid[ix * n + iz], grid[(ix + jx) * n + iz + jz]) else {
                    continue;
                };
                let mut r = rng.fork("walkway", ((ix * n + iz) * 2 + k) as u64);
                if !r.chance(s.bands) {
                    continue;
                }
                let y = a.h.min(c.h) * r.range(0.3, 0.8);
                let (mid_x, mid_z) = ((a.x + c.x) * 0.5, (a.z + c.z) * 0.5);
                let size = if jx == 1 {
                    let gap = (c.x - c.w * 0.5) - (a.x + a.w * 0.5);
                    DVec3::new(gap + 0.4, 0.5, a.d.min(c.d) * 0.3)
                } else {
                    let gap = (c.z - c.d * 0.5) - (a.z + a.d * 0.5);
                    DVec3::new(a.w.min(c.w) * 0.3, 0.5, gap + 0.4)
                };
                trim(b, DVec3::new(mid_x, y, mid_z), size)?;
            }
        }
    }
    windows(b, &faces, s.windows, rng)
}
