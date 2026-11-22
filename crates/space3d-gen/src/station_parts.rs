//! Station building blocks: round drums along any axis, oriented slabs, docking ports and
//! solar-array pairs. Each part is its own closed shell pushed into a [`MeshBuilder`].

use glam::{DMat4, DQuat, DVec3};
use space3d_mesh::MeshError;
use space3d_mesh::primitives::{cuboid, cylinder};

use crate::parts::MeshBuilder;
use crate::robot_parts::lit;
use crate::surface::Surface;

/// Sides of a station drum: stations are big and smooth, rounder than robot parts.
const SIDES: u32 = 16;

/// A cylinder of `length` and `radius` centred on `centre`, its axis along unit `axis`.
pub(crate) fn drum(
    b: &mut MeshBuilder,
    (centre, axis): (DVec3, DVec3),
    (length, radius): (f64, f64),
    surface: Surface,
) -> Result<(), MeshError> {
    let turn = DQuat::from_rotation_arc(DVec3::Y, axis);
    let at = DMat4::from_rotation_translation(turn, centre);
    b.push_as(&cylinder(radius, length, SIDES)?, at, surface);
    Ok(())
}

/// A box of `size` centred on `centre`, turned so its local X axis points along unit `dir`
/// (and local Y stays up when `dir` is horizontal).
pub(crate) fn slab(
    b: &mut MeshBuilder,
    (centre, dir): (DVec3, DVec3),
    size: DVec3,
    surface: Surface,
) -> Result<(), MeshError> {
    let turn = DQuat::from_rotation_arc(DVec3::X, dir);
    let at = DMat4::from_rotation_translation(turn, centre);
    b.push_as(&cuboid(size)?, at, surface);
    Ok(())
}

/// A docking port: a short collar from `base` along unit `axis`, with its glowing mouth.
pub(crate) fn port(
    b: &mut MeshBuilder,
    (base, axis): (DVec3, DVec3),
    (length, radius): (f64, f64),
    lights: bool,
) -> Result<(), MeshError> {
    drum(
        b,
        (base + axis * (length * 0.5), axis),
        (length, radius),
        Surface::Trim,
    )?;
    let mouth = base + axis * (length + radius * 0.05);
    drum(b, (mouth, axis), (radius * 0.1, radius * 0.7), lit(lights))
}

/// Two flat solar arrays, `span` long and `depth` wide, reaching out left and right (±X) of
/// `centre` and leaving `gap` between them.
pub(crate) fn panel_pair(
    b: &mut MeshBuilder,
    centre: DVec3,
    (span, depth, gap): (f64, f64, f64),
) -> Result<(), MeshError> {
    let thickness = (span * 0.015).max(1e-3);
    for side in [-1.0, 1.0] {
        let x = side * (gap * 0.5 + span * 0.5);
        let at = centre + DVec3::X * x;
        slab(
            b,
            (at, DVec3::X),
            DVec3::new(span, thickness, depth),
            Surface::Trim,
        )?;
    }
    Ok(())
}
