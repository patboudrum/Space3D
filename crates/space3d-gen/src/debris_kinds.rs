//! The three debris layouts. Sizes are fractions of `size` (`u` below); everything stays within
//! `±size / 2` on every axis.

use std::f64::consts::TAU;

use glam::{DMat4, DQuat, DVec3};
use space3d_mesh::MeshError;
use space3d_mesh::primitives::torus;

use crate::debris::Spec;
use crate::debris_parts::{REACH, shard, turned_box, within};
use crate::parts::MeshBuilder;
use crate::rng::GenRng;
use crate::robot_parts::{block, lit, rod};
use crate::station_parts::{drum, slab};
use crate::surface::Surface;

/// Loose fragments (`s.pieces` of them) scattered around the centre of the object.
fn cloud(
    b: &mut MeshBuilder,
    s: &Spec,
    rng: &GenRng,
    spread: f64,
    count: u32,
) -> Result<(), MeshError> {
    let u = s.size;
    for i in 0..count {
        let mut j = rng.fork("shard", u64::from(i));
        let at = within(&mut j, spread * u);
        shard(b, &mut j, (at, u), s.lights)?;
    }
    Ok(())
}

/// A drifting cloud of torn plates, struts, tanks and chunks. Damage spreads it out.
pub(crate) fn scrap(b: &mut MeshBuilder, s: &Spec, rng: &GenRng) -> Result<(), MeshError> {
    let spread = (0.5 - REACH) * (0.55 + 0.45 * s.damage);
    cloud(b, s, rng, spread, s.pieces.max(1))
}

/// A broken ship: an intact cockpit and engine joined by a skeleton of ribs and stringers,
/// with the hull plates torn away more as the damage grows, and fragments drifting off.
pub(crate) fn wreck(b: &mut MeshBuilder, s: &Spec, rng: &GenRng) -> Result<(), MeshError> {
    let (u, d) = (s.size, s.damage);
    let along = DVec3::X;
    let radius = 0.1 * u;
    let mut j = rng.fork("hull", 0);
    // Cockpit at the front (+X) with its lit windows and, when lit, an emergency light.
    drum(
        b,
        (along * (0.2 * u), along),
        (0.1 * u, 0.085 * u),
        Surface::Hull,
    )?;
    for k in 0..3 {
        let x = (0.17 + 0.03 * f64::from(k)) * u;
        let at = DVec3::new(x, 0.087 * u, 0.0);
        slab(
            b,
            (at, along),
            DVec3::new(0.02 * u, 0.004 * u, 0.03 * u),
            Surface::Window,
        )?;
    }
    if s.lights {
        block(
            b,
            DVec3::new(0.2 * u, 0.0, 0.09 * u),
            DVec3::splat(0.012 * u),
            Surface::Port,
        )?;
    }
    // Engine at the back, its exhaust dark when the lights are off.
    drum(
        b,
        (along * (-0.27 * u), along),
        (0.08 * u, 0.08 * u),
        Surface::Trim,
    )?;
    drum(
        b,
        (along * (-0.32 * u), along),
        (0.02 * u, 0.05 * u),
        lit(s.lights),
    )?;
    // Ribs along the tube (the first one always stays).
    let turn = DQuat::from_rotation_arc(DVec3::Y, along);
    for k in 0..5 {
        if k > 0 && j.chance(0.5 * d) {
            continue;
        }
        let x = (-0.22 + 0.08 * f64::from(k)) * u;
        let at = DMat4::from_rotation_translation(turn, DVec3::X * x);
        b.push(&torus(radius, 0.006 * u, 16, 6)?, at);
    }
    // Stringers: they snap short of the cockpit the more the ship is damaged.
    for k in 0..8 {
        let t = TAU * f64::from(k) / 8.0;
        let side = DVec3::new(0.0, t.cos(), t.sin()) * radius;
        let kept = j.unit();
        if kept < 0.6 * d {
            continue;
        }
        let reach = 0.37 * (1.0 - 0.8 * d * j.unit());
        let (from, to) = (
            side + along * (-0.22 * u),
            side + along * ((-0.22 + reach) * u),
        );
        rod(b, (from, to), (0.006 * u, 0.004 * u), Surface::Trim)?;
    }
    // Hull plates still in place, each tangent to the tube.
    for k in 0..8 {
        let t = TAU * f64::from(k) / 8.0;
        let radial = DVec3::new(0.0, t.cos(), t.sin());
        let (x, long) = (j.range(-0.2, 0.1), j.range(0.08, 0.16));
        if j.chance(0.15 + 0.85 * d) {
            continue;
        }
        let size = DVec3::new(long * u, 0.005 * u, 0.7 * radius * 0.8);
        let at = DVec3::X * (x * u) + radial * (radius + 0.003 * u);
        let turn = DQuat::from_rotation_arc(DVec3::Y, radial);
        turned_box(b, (at, turn), size, Surface::Hull)?;
    }
    cloud(b, s, rng, 0.5 - REACH, s.pieces)
}

/// A dead satellite: a body with one solar array snapped and bent, a tilted dish and an
/// antenna; fragments drift around it.
pub(crate) fn satellite(b: &mut MeshBuilder, s: &Spec, rng: &GenRng) -> Result<(), MeshError> {
    let (u, d) = (s.size, s.damage);
    let body = 0.14 * u;
    block(b, DVec3::ZERO, DVec3::splat(body), Surface::Hull)?;
    // Intact array on the left, the right one shorter and bent up by the damage.
    let thickness = DVec3::new(0.3 * u, 0.004 * u, 0.14 * u);
    slab(
        b,
        (DVec3::X * (-0.22 * u), DVec3::X),
        thickness,
        Surface::Trim,
    )?;
    let (angle, length) = (1.1 * d, 0.3 * (1.0 - 0.5 * d) * u);
    let dir = DVec3::new(angle.cos(), angle.sin(), 0.0);
    let root = DVec3::X * (0.07 * u);
    let size = DVec3::new(length, 0.004 * u, 0.14 * u);
    slab(b, (root + dir * (length * 0.5), dir), size, Surface::Trim)?;
    // Dish on a mast, knocked off axis by the damage.
    let aim = DVec3::new(1.5 * d, 1.0, d).normalize();
    let mast = DVec3::Y * (0.14 * u);
    rod(
        b,
        (DVec3::Y * (0.07 * u), mast),
        (0.006 * u, 0.004 * u),
        Surface::Trim,
    )?;
    drum(
        b,
        (mast + aim * (0.01 * u), aim),
        (0.012 * u, 0.07 * u),
        Surface::Hull,
    )?;
    // Antenna underneath, a beacon on its tip when lit.
    let tip = DVec3::new(0.02 * u, -0.2 * u, 0.0);
    rod(
        b,
        (DVec3::Y * (-0.07 * u), tip),
        (0.005 * u, 0.003 * u),
        Surface::Trim,
    )?;
    let tip_surface = if s.lights {
        Surface::Beacon
    } else {
        Surface::Trim
    };
    block(b, tip, DVec3::splat(0.012 * u), tip_surface)?;
    // Two propellant tanks on the back.
    for side in [-1.0, 1.0] {
        let at = DVec3::new(side * 0.035 * u, 0.0, -0.1 * u);
        drum(b, (at, DVec3::Z), (0.07 * u, 0.025 * u), Surface::Hull)?;
    }
    cloud(b, s, rng, 0.5 - REACH, s.pieces)
}
