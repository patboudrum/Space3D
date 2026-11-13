//! The drone: a round body on landing skids, rotor arms (`limbs` of them), a sensor pod and a
//! tool (`hands`) under the belly. Sizes are fractions of the height `H`; the body's top is at
//! exactly `H`, the skids' feet on the ground.

use glam::{DMat4, DVec3};
use space3d_mesh::MeshError;
use space3d_mesh::primitives::uv_sphere;

use crate::parts::MeshBuilder;
use crate::rng::GenRng;
use crate::robot::Spec;
use crate::robot_parts::{Leg, block, hand, head, leg, lit, ring, rod};
use crate::surface::Surface;

/// Builds the drone described by `s`.
pub(crate) fn drone(b: &mut MeshBuilder, s: &Spec, rng: &GenRng) -> Result<(), MeshError> {
    let u = s.height;
    let t = 0.7 + 0.6 * s.bulk;
    let mut j = rng.fork("proportions", 0);
    let reach = u * j.range(0.8, 1.1);
    let body = DVec3::new(0.0, 0.61 * u, 0.0);
    let shell = DMat4::from_scale_rotation_translation(
        DVec3::new(0.5 * u, 0.39 * u, 0.5 * u),
        glam::DQuat::IDENTITY,
        body,
    );
    b.push_as(&uv_sphere(1.0, 12, 8)?, shell, Surface::Hull);
    if s.lights {
        // Belly glow.
        block(
            b,
            body - DVec3::Y * (0.37 * u),
            DVec3::new(0.2 * u, 0.02 * u, 0.2 * u),
            lit(true),
        )?;
    }

    let arms = s.limbs.clamp(3, 8);
    let rotor = (0.3 * u).min(0.45 * reach * (std::f64::consts::PI / f64::from(arms)).sin());
    let plated = rng.fork("armor", 0).chance(s.armor);
    for out in ring(arms) {
        let root = body + out * (0.4 * u);
        let tip = body + out * reach + DVec3::Y * (0.03 * u);
        rod(b, (root, tip), (0.04 * u * t, 0.03 * u * t), Surface::Hull)?;
        let top = tip + DVec3::Y * (0.09 * u);
        rod(b, (tip, top), (0.06 * u, 0.05 * u), Surface::Trim)?;
        rod(
            b,
            (top, top + DVec3::Y * (0.012 * u)),
            (rotor, rotor),
            Surface::Trim,
        )?;
        if plated {
            block(
                b,
                root + DVec3::Y * (0.02 * u),
                DVec3::new(0.14 * u, 0.03 * u, 0.14 * u),
                Surface::Trim,
            )?;
        }
        if s.lights {
            // Navigation lights: red on the left, green on the right, white on the centre line.
            let light = match out.x {
                x if x < -1e-6 => Surface::Port,
                x if x > 1e-6 => Surface::Starboard,
                _ => Surface::Beacon,
            };
            block(
                b,
                tip + out * (0.07 * u) + DVec3::Y * (0.03 * u),
                DVec3::splat(0.04 * u),
                light,
            )?;
        }
    }

    // Sensor pod at the front of the belly, tool hanging below the middle.
    head(
        b,
        s.head,
        DVec3::new(0.0, 0.3 * u, 0.38 * u),
        0.16 * u,
        s.lights,
    )?;
    hand(b, s.hands, body - DVec3::Y * (0.3 * u), 0.07 * u, s.lights)?;

    for out in ring(4) {
        leg(
            b,
            &Leg {
                hip: out * (0.28 * u) + DVec3::Y * (0.33 * u),
                ankle: out * (0.45 * u) + DVec3::Y * (0.03 * u),
                bend: out * (0.05 * u),
                radius: 0.012 * u * t,
                foot: (0.08 * u, 0.08 * u),
            },
        )?;
    }
    if rng.fork("details", 0).chance(s.details) {
        crate::building_facade::antenna(b, body + DVec3::Y * (0.39 * u), 0.1 * u, 0.012 * u)?;
    }
    Ok(())
}
