//! The robot part library: tapered rods, joints, legs, arms, heads, hands and thrusters.
//!
//! Every part is its own closed shell pushed into a [`MeshBuilder`]; the body builders
//! (`robot_body`, `robot_drone`) only decide where parts go. Up is `+Y`, the front is `+Z`.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use glam::{DMat4, DQuat, DVec3};
use space3d_mesh::primitives::{cuboid, cylinder, uv_sphere};
use space3d_mesh::{HalfEdgeMesh, MeshError};

use crate::parts::MeshBuilder;
use crate::surface::Surface;

/// Head styles (the `head` choice of the robot generator).
pub(crate) const HEADS: &[&str] = &["dome", "box", "visor", "cyclops"];
/// What an arm ends in (the `hands` choice).
pub(crate) const HANDS: &[&str] = &["fists", "claws", "cannons"];

/// Sides of a round part: coarse on purpose, robots are made of many parts.
const SIDES: u32 = 8;

/// Unit horizontal directions of `n` evenly spaced limbs (front is `+Z`), mirror-symmetric about
/// `X = 0` for every `n`: two legs stand left and right, four stand at the diagonals.
pub(crate) fn ring(n: u32) -> Vec<DVec3> {
    let offset = if n.is_multiple_of(2) {
        PI / f64::from(n)
    } else {
        0.0
    };
    (0..n)
        .map(|i| {
            let t = FRAC_PI_2 + offset + TAU * f64::from(i) / f64::from(n);
            DVec3::new(t.cos(), 0.0, t.sin())
        })
        .collect()
}

/// The surface of a light: glowing, or a dark inert part when the robot has its lights off.
pub(crate) fn lit(lights: bool) -> Surface {
    if lights { Surface::Glow } else { Surface::Trim }
}

/// A cylinder along Y of height 1 with radius `r0` at the bottom and `r1` at the top.
fn tapered(r0: f64, r1: f64) -> Result<HalfEdgeMesh, MeshError> {
    let (mut positions, faces) = cylinder(1.0, 1.0, SIDES)?.to_polygons();
    for p in &mut positions {
        let r = if p.y < 0.0 { r0 } else { r1 };
        p.x *= r;
        p.z *= r;
    }
    HalfEdgeMesh::from_polygons(&positions, &faces)
}

/// A rod from `a` (radius `ra`) to `c` (radius `rc`); nothing if the ends coincide.
pub(crate) fn rod(
    b: &mut MeshBuilder,
    (a, c): (DVec3, DVec3),
    (ra, rc): (f64, f64),
    surface: Surface,
) -> Result<(), MeshError> {
    let length = a.distance(c);
    if length < 1e-9 {
        return Ok(());
    }
    let turn = DQuat::from_rotation_arc(DVec3::Y, (c - a) / length);
    let at =
        DMat4::from_scale_rotation_translation(DVec3::new(1.0, length, 1.0), turn, (a + c) * 0.5);
    b.push_as(&tapered(ra, rc)?, at, surface);
    Ok(())
}

/// A joint or dome: a small sphere.
pub(crate) fn ball(
    b: &mut MeshBuilder,
    centre: DVec3,
    radius: f64,
    surface: Surface,
) -> Result<(), MeshError> {
    b.push_as(
        &uv_sphere(radius, SIDES, 6)?,
        DMat4::from_translation(centre),
        surface,
    );
    Ok(())
}

/// An axis-aligned box of `size` centred on `centre`.
pub(crate) fn block(
    b: &mut MeshBuilder,
    centre: DVec3,
    size: DVec3,
    surface: Surface,
) -> Result<(), MeshError> {
    b.push_as(&cuboid(size)?, DMat4::from_translation(centre), surface);
    Ok(())
}

/// A leg (or landing skid): hip → knee → ankle, with a foot on the ground below the ankle.
pub(crate) struct Leg {
    pub hip: DVec3,
    /// Where the leg meets its foot; `ankle.y` is the foot's height.
    pub ankle: DVec3,
    /// How far the knee sticks out of the straight hip-ankle line.
    pub bend: DVec3,
    pub radius: f64,
    /// Foot width and length.
    pub foot: (f64, f64),
}

/// Builds `leg`; returns the knee position (armor goes there).
pub(crate) fn leg(b: &mut MeshBuilder, leg: &Leg) -> Result<DVec3, MeshError> {
    let knee = (leg.hip + leg.ankle) * 0.5 + leg.bend;
    let r = leg.radius;
    rod(b, (leg.hip, knee), (r, r * 0.95), Surface::Hull)?;
    rod(b, (knee, leg.ankle), (r * 0.95, r * 0.7), Surface::Hull)?;
    ball(b, leg.hip, r * 1.15, Surface::Trim)?;
    ball(b, knee, r * 1.0, Surface::Trim)?;
    ball(b, leg.ankle, r * 0.85, Surface::Trim)?;
    let (width, length) = leg.foot;
    let sole = DVec3::new(leg.ankle.x, leg.ankle.y * 0.5, leg.ankle.z + length * 0.15);
    block(
        b,
        sole,
        DVec3::new(width, leg.ankle.y, length),
        Surface::Hull,
    )?;
    Ok(knee)
}

/// An arm: shoulder → elbow → wrist, with joint balls (the hand is added by [`hand`]).
pub(crate) fn arm(
    b: &mut MeshBuilder,
    (shoulder, elbow, wrist): (DVec3, DVec3, DVec3),
    radius: f64,
) -> Result<(), MeshError> {
    rod(b, (shoulder, elbow), (radius, radius * 0.85), Surface::Hull)?;
    rod(
        b,
        (elbow, wrist),
        (radius * 0.9, radius * 0.7),
        Surface::Hull,
    )?;
    ball(b, shoulder, radius * 1.2, Surface::Trim)?;
    ball(b, elbow, radius * 0.95, Surface::Trim)
}

/// What an arm ends in, at `wrist`, `size` being the palm width. Fists and claws hang down;
/// a cannon points forward.
pub(crate) fn hand(
    b: &mut MeshBuilder,
    kind: &str,
    wrist: DVec3,
    size: f64,
    lights: bool,
) -> Result<(), MeshError> {
    let down = DVec3::NEG_Y;
    match kind {
        "claws" => {
            let palm = DVec3::new(size * 0.9, size * 0.5, size * 0.6);
            block(b, wrist + down * (size * 0.25), palm, Surface::Hull)?;
            for dx in [-0.3, 0.0, 0.3] {
                let root = wrist + down * (size * 0.5) + DVec3::X * (dx * size);
                let tip = root + DVec3::new(dx * size * 0.5, -size, size * 0.2);
                rod(b, (root, tip), (size * 0.14, size * 0.03), Surface::Trim)?;
            }
            Ok(())
        }
        "cannons" => {
            ball(b, wrist, size * 0.5, Surface::Trim)?;
            let muzzle = wrist + DVec3::Z * (size * 2.4);
            rod(
                b,
                (wrist, muzzle),
                (size * 0.34, size * 0.28),
                Surface::Trim,
            )?;
            let flash = muzzle + DVec3::Z * (size * 0.08);
            rod(b, (muzzle, flash), (size * 0.2, size * 0.2), lit(lights))
        }
        _ => {
            let fist = DVec3::new(size, size * 1.1, size * 0.85);
            block(b, wrist + down * (size * 0.5), fist, Surface::Hull)
        }
    }
}

/// A head whose vertical extent is exactly `size`, standing on `base` (bottom centre), with its
/// eye or visor on the front (`+Z`).
pub(crate) fn head(
    b: &mut MeshBuilder,
    kind: &str,
    base: DVec3,
    size: f64,
    lights: bool,
) -> Result<(), MeshError> {
    let mid = base + DVec3::Y * (size * 0.5);
    let eye = lit(lights);
    // (width, height, front z) of the glowing slit.
    let slit = |b: &mut MeshBuilder, w: f64, h: f64, z: f64| {
        let size3 = DVec3::new(size * w, size * h, size * 0.1);
        block(b, mid + DVec3::Z * (size * z), size3, eye)
    };
    match kind {
        "box" => {
            let skull = DVec3::new(size * 0.8, size, size * 0.8);
            block(b, mid, skull, Surface::Hull)?;
            slit(b, 0.5, 0.14, 0.4)
        }
        "visor" => {
            let skull = DVec3::new(size, size, size * 0.95);
            block(b, mid, skull, Surface::Hull)?;
            slit(b, 0.9, 0.25, 0.475)
        }
        "cyclops" => {
            let top = base + DVec3::Y * size;
            rod(b, (base, top), (size * 0.5, size * 0.4), Surface::Hull)?;
            ball(b, mid + DVec3::Z * (size * 0.42), size * 0.2, eye)
        }
        _ => {
            ball(b, mid, size * 0.5, Surface::Hull)?;
            slit(b, 0.55, 0.12, 0.48)
        }
    }
}

/// A thruster: a bell from `base` along unit `dir`, with its exhaust glow at the end.
pub(crate) fn thruster(
    b: &mut MeshBuilder,
    base: DVec3,
    dir: DVec3,
    (radius, length): (f64, f64),
    lights: bool,
) -> Result<(), MeshError> {
    let tip = base + dir * length;
    rod(b, (base, tip), (radius * 0.7, radius), Surface::Trim)?;
    let flame = tip + dir * (radius * 0.15);
    rod(b, (tip, flame), (radius * 0.8, radius * 0.8), lit(lights))
}
