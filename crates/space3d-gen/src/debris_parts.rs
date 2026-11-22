//! Debris building blocks: random tumbling orientations and the loose fragments (plates,
//! struts, tanks, chunks) that drift around a wreck or make up a scrap cloud.

use std::f64::consts::TAU;

use glam::{DMat4, DQuat, DVec3};
use space3d_mesh::MeshError;
use space3d_mesh::primitives::cuboid;

use crate::parts::MeshBuilder;
use crate::rng::GenRng;
use crate::robot_parts::{block, rod};
use crate::station_parts::drum;
use crate::surface::Surface;

/// A uniformly random unit vector.
pub(crate) fn direction(rng: &mut GenRng) -> DVec3 {
    let (y, t) = (rng.range(-1.0, 1.0), rng.range(0.0, TAU));
    let flat = (1.0 - y * y).max(0.0).sqrt();
    DVec3::new(flat * t.cos(), y, flat * t.sin())
}

/// A random orientation.
pub(crate) fn tumble(rng: &mut GenRng) -> DQuat {
    DQuat::from_axis_angle(direction(rng), rng.range(0.0, TAU))
}

/// A box of `size` centred on `centre`, turned by `turn`.
pub(crate) fn turned_box(
    b: &mut MeshBuilder,
    (centre, turn): (DVec3, DQuat),
    size: DVec3,
    surface: Surface,
) -> Result<(), MeshError> {
    let at = DMat4::from_rotation_translation(turn, centre);
    b.push_as(&cuboid(size)?, at, surface);
    Ok(())
}

/// The largest distance from a fragment's centre to any of its points, as a fraction of `size`.
/// A fragment placed within `0.5 - REACH` of the centre of the cloud stays in the bounding box.
pub(crate) const REACH: f64 = 0.12;

/// One loose fragment around `centre`: a torn plate, a bent strut, a tank or a chunk, spinning
/// in a random direction. Every kind stays within [`REACH`] · `u` of `centre`. `lights` may add
/// a red emergency light on it (never when the lights are off).
pub(crate) fn shard(
    b: &mut MeshBuilder,
    rng: &mut GenRng,
    (centre, u): (DVec3, f64),
    lights: bool,
) -> Result<(), MeshError> {
    let turn = tumble(rng);
    let axis = turn * DVec3::Y;
    match rng.index(4) {
        0 => {
            let size = DVec3::new(
                rng.range(0.06, 0.16),
                rng.range(0.004, 0.01),
                rng.range(0.05, 0.15),
            );
            turned_box(b, (centre, turn), size * u, Surface::Hull)?;
        }
        1 => {
            let half = rng.range(0.04, 0.1) * u;
            let (ra, rc) = (rng.range(0.006, 0.012) * u, rng.range(0.003, 0.008) * u);
            rod(
                b,
                (centre - axis * half, centre + axis * half),
                (ra, rc),
                Surface::Trim,
            )?;
        }
        2 => {
            let (length, radius) = (rng.range(0.06, 0.12) * u, rng.range(0.02, 0.04) * u);
            drum(b, (centre, axis), (length, radius), Surface::Hull)?;
        }
        _ => {
            let size = DVec3::new(
                rng.range(0.03, 0.08),
                rng.range(0.03, 0.08),
                rng.range(0.03, 0.08),
            );
            turned_box(b, (centre, turn), size * u, Surface::Trim)?;
        }
    }
    if lights && rng.chance(0.2) {
        block(
            b,
            centre + axis * (0.01 * u),
            DVec3::splat(0.008 * u),
            Surface::Port,
        )?;
    }
    Ok(())
}

/// A random point in a ball of `radius` around the origin (denser towards the middle).
pub(crate) fn within(rng: &mut GenRng, radius: f64) -> DVec3 {
    direction(rng) * (radius * rng.unit().sqrt())
}
