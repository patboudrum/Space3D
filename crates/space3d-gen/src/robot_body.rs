//! The two-armed robots: the humanoid and the mech share one builder, driven by a [`Profile`].
//!
//! Everything is laid out from the height `H` (fractions of it, so the robot scales as a whole);
//! the head fills whatever is left above the neck, so the robot is exactly `H` tall before any
//! antenna. Parts off the centre line are built for both sides from the same random values, so
//! the robot is symmetric left/right until `asymmetry` changes the right arm and shoulder.

use glam::DVec3;
use space3d_mesh::MeshError;

use crate::building_facade::{antenna, trim};
use crate::parts::MeshBuilder;
use crate::rng::GenRng;
use crate::robot::Spec;
use crate::robot_parts::{HANDS, Leg, arm, block, hand, head, leg, ring, rod, thruster};
use crate::surface::Surface;

/// Proportions of a body, as fractions of the height.
struct Profile {
    foot: f64,
    hip: f64,
    /// Hip → shoulder.
    torso: f64,
    /// Where the head's base is (its size is what remains up to the top).
    head_base: f64,
    torso_hw: f64,
    torso_hd: f64,
    pelvis_hw: f64,
    limb: f64,
    upper_arm: f64,
    fore_arm: f64,
    hand: f64,
    pad: f64,
}

const HUMANOID: Profile = Profile {
    foot: 0.035,
    hip: 0.50,
    torso: 0.30,
    head_base: 0.86,
    torso_hw: 0.12,
    torso_hd: 0.075,
    pelvis_hw: 0.09,
    limb: 0.03,
    upper_arm: 0.17,
    fore_arm: 0.16,
    hand: 0.05,
    pad: 0.07,
};

const MECH: Profile = Profile {
    foot: 0.07,
    hip: 0.40,
    torso: 0.36,
    head_base: 0.83,
    torso_hw: 0.21,
    torso_hd: 0.14,
    pelvis_hw: 0.15,
    limb: 0.05,
    upper_arm: 0.15,
    fore_arm: 0.15,
    hand: 0.09,
    pad: 0.12,
};

/// A humanoid (`mech == false`) or a mech with `limbs` legs standing on the ground at `y = 0`.
pub(crate) fn biped(
    b: &mut MeshBuilder,
    s: &Spec,
    rng: &GenRng,
    mech: bool,
) -> Result<(), MeshError> {
    let p = if mech { MECH } else { HUMANOID };
    let u = s.height;
    let mut j = rng.fork("proportions", 0);
    let (k_w, k_hip) = (j.range(0.92, 1.08), j.range(-0.03, 0.03));
    let t = (0.7 + 0.6 * s.bulk) * k_w;
    let (hw, hd) = (p.torso_hw * t * u, p.torso_hd * t * u);
    let limb = p.limb * t * u;
    let hip_y = (p.hip + k_hip) * u;
    let shoulder_y = hip_y + p.torso * u;
    let top_y = shoulder_y + 0.02 * u;
    let mut armor = rng.fork("armor", 0);
    let [pads, plate, guards] = [
        armor.chance(s.armor),
        armor.chance(s.armor),
        armor.chance(s.armor),
    ];

    // Torso: waist + chest for the humanoid, one slab for the mech.
    let chest_lo = if mech {
        hip_y
    } else {
        hip_y + 0.45 * p.torso * u
    };
    if !mech {
        let waist = DVec3::new(hw * 1.3, chest_lo - hip_y, hd * 1.6);
        block(
            b,
            DVec3::new(0.0, (hip_y + chest_lo) * 0.5, 0.0),
            waist,
            Surface::Hull,
        )?;
    }
    let chest = DVec3::new(hw * 2.0, top_y - chest_lo, hd * 2.0);
    block(
        b,
        DVec3::new(0.0, (chest_lo + top_y) * 0.5, 0.0),
        chest,
        Surface::Hull,
    )?;
    let head_y = p.head_base * u;
    rod(
        b,
        (DVec3::new(0.0, top_y, 0.0), DVec3::new(0.0, head_y, 0.0)),
        (limb * 0.8, limb * 0.8),
        Surface::Trim,
    )?;
    head(
        b,
        s.head,
        DVec3::new(0.0, head_y, 0.0),
        u - head_y,
        s.lights,
    )?;
    if s.lights {
        // Chest light (humanoid) / lit cockpit slab (mech), on the front.
        let (drop, size, kind) = if mech {
            (
                0.06,
                DVec3::new(hw * 1.2, 0.09 * u, 0.02 * u),
                Surface::Window,
            )
        } else {
            (0.07, DVec3::splat(0.03 * u), Surface::Beacon)
        };
        block(b, DVec3::new(0.0, shoulder_y - drop * u, hd), size, kind)?;
    }
    if plate {
        let size = DVec3::new(hw * 1.5, (top_y - chest_lo) * 0.5, 0.02 * u);
        block(
            b,
            DVec3::new(0.0, chest_lo + (top_y - chest_lo) * 0.4, hd),
            size,
            Surface::Trim,
        )?;
    }

    legs(b, s, &p, [hip_y, t], mech, guards)?;
    arms(b, s, rng, &p, [shoulder_y, hw, limb, t], pads)?;
    gear(b, s, rng, [top_y, hw, hd])
}

/// Pelvis and legs: a ring of `n` legs (two for the humanoid and the biped mech).
fn legs(
    b: &mut MeshBuilder,
    s: &Spec,
    p: &Profile,
    [hip_y, t]: [f64; 2],
    mech: bool,
    guards: bool,
) -> Result<(), MeshError> {
    let u = s.height;
    let n = if mech { s.limbs.clamp(2, 6) } else { 2 };
    let spider = n > 2;
    let r_hip = if spider {
        p.torso_hw * 0.9
    } else {
        p.pelvis_hw * 0.6
    } * t
        * u;
    let r_foot = r_hip * if spider { 1.9 } else { 1.1 };
    let foot_y = p.foot * u;
    let pelvis = DVec3::new(
        2.0 * (r_hip + p.limb * t * u),
        0.07 * u,
        2.0 * (r_hip + p.limb * t * u),
    );
    block(b, DVec3::new(0.0, hip_y, 0.0), pelvis, Surface::Trim)?;
    for out in ring(n) {
        let bend = if spider {
            out * (0.12 * u) + DVec3::Y * (0.15 * u)
        } else {
            out * (0.02 * u) + DVec3::Z * (0.05 * u)
        };
        let knee = leg(
            b,
            &Leg {
                hip: out * r_hip + DVec3::Y * hip_y,
                ankle: out * r_foot + DVec3::Y * foot_y,
                bend,
                radius: p.limb * t * u * 1.2,
                foot: (p.limb * t * u * 2.4, p.limb * t * u * 4.0),
            },
        )?;
        if guards {
            let side = if spider { out } else { DVec3::Z };
            let size = DVec3::splat(p.limb * t * u * 2.2);
            block(b, knee + side * (p.limb * t * u * 1.1), size, Surface::Trim)?;
        }
    }
    Ok(())
}

/// Both arms; with `asymmetry` the right one may end in another hand and carry a bigger pad.
fn arms(
    b: &mut MeshBuilder,
    s: &Spec,
    rng: &GenRng,
    p: &Profile,
    [shoulder_y, hw, limb, t]: [f64; 4],
    pads: bool,
) -> Result<(), MeshError> {
    let u = s.height;
    let mut a = rng.fork("asymmetry", 0);
    let (odd, odd_hand) = (a.chance(s.asymmetry), HANDS[a.index(HANDS.len())]);
    for side in [-1.0, 1.0] {
        let right = side > 0.0;
        let shoulder = DVec3::new(side * (hw + limb * 0.8), shoulder_y - 0.015 * u, 0.0);
        let elbow = shoulder + DVec3::new(side * 0.015 * u, -p.upper_arm * u, 0.02 * u);
        let wrist = elbow + DVec3::new(0.0, -p.fore_arm * u, 0.06 * u);
        arm(b, (shoulder, elbow, wrist), limb * 0.9)?;
        let kind = if right && odd { odd_hand } else { s.hands };
        hand(b, kind, wrist, p.hand * t * u, s.lights)?;
        if pads {
            let grow = if right { 1.0 + 0.8 * s.asymmetry } else { 1.0 };
            let size = DVec3::new(p.pad * u, 0.05 * u, p.pad * u * 1.1) * grow;
            let top = DVec3::new(side * (hw + limb * 0.9), shoulder_y + 0.03 * u, 0.0);
            block(b, top, size, Surface::Trim)?;
        }
    }
    Ok(())
}

/// Extras scaled by `details`: backpack with thrusters, chest panels, a head antenna.
fn gear(
    b: &mut MeshBuilder,
    s: &Spec,
    rng: &GenRng,
    [top_y, hw, hd]: [f64; 3],
) -> Result<(), MeshError> {
    let u = s.height;
    let mut r = rng.fork("details", 0);
    let [pack, mast] = [r.chance(s.details), r.chance(s.details)];
    if pack {
        let pack_y = top_y - 0.1 * u;
        let size = DVec3::new(hw * 1.2, 0.16 * u, 0.08 * u);
        block(
            b,
            DVec3::new(0.0, pack_y, -(hd + 0.04 * u)),
            size,
            Surface::Trim,
        )?;
        let back = DVec3::new(0.0, -0.5, -0.85).normalize();
        for x in [-0.4, 0.4] {
            let base = DVec3::new(x * hw, pack_y - 0.08 * u, -(hd + 0.04 * u));
            thruster(b, base, back, (0.025 * u, 0.06 * u), s.lights)?;
        }
    }
    for i in 0..(s.details * 5.0) as u64 {
        let mut q = r.fork("panel", i);
        let (x, y) = (q.range(0.2, 0.9) * hw, q.range(0.3, 0.9));
        for side in [-1.0, 1.0] {
            let c = DVec3::new(side * x, top_y - y * 0.2 * u, hd);
            trim(b, c, DVec3::new(0.04 * u, 0.03 * u, 0.012 * u))?;
        }
    }
    if mast {
        let base = DVec3::new(0.0, u, 0.0);
        if s.lights {
            antenna(b, base, 0.08 * u, 0.012 * u)?;
        } else {
            trim(
                b,
                base + DVec3::Y * (0.04 * u),
                DVec3::new(0.012 * u, 0.08 * u, 0.012 * u),
            )?;
        }
    }
    Ok(())
}
