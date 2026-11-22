//! The three station layouts. Sizes are fractions of `size` (`u` below).

use std::f64::consts::TAU;

use glam::DVec3;
use space3d_mesh::MeshError;
use space3d_mesh::primitives::torus;

use crate::parts::MeshBuilder;
use crate::rng::GenRng;
use crate::robot_parts::{block, ring, rod};
use crate::station::Spec;
use crate::station_parts::{drum, panel_pair, port, slab};
use crate::surface::Surface;

/// Unit horizontal direction at angle `t` around Y.
fn around(t: f64) -> DVec3 {
    DVec3::new(t.cos(), 0.0, t.sin())
}

/// A mast from `base` up to `tip`, with a beacon on its end.
fn mast(b: &mut MeshBuilder, (base, tip): (DVec3, DVec3), u: f64) -> Result<(), MeshError> {
    rod(b, (base, tip), (0.006 * u, 0.003 * u), Surface::Trim)?;
    block(b, tip, DVec3::splat(0.012 * u), Surface::Beacon)
}

/// A spinning wheel: a hub with docking ports, spokes, a ring with habitat modules and windows.
pub(crate) fn wheel(b: &mut MeshBuilder, s: &Spec, rng: &GenRng) -> Result<(), MeshError> {
    let u = s.size;
    let (major, minor) = (0.42 * u, 0.045 * u);
    b.push(&torus(major, minor, 40, 10)?, glam::DMat4::IDENTITY);
    // Hub, docking ports above and below, a mast with a beacon.
    drum(
        b,
        (DVec3::ZERO, DVec3::Y),
        (0.3 * u, 0.09 * u),
        Surface::Hull,
    )?;
    for up in [1.0, -1.0] {
        port(
            b,
            (DVec3::Y * (up * 0.15 * u), DVec3::Y * up),
            (0.06 * u, 0.04 * u),
            s.lights,
        )?;
    }
    mast(b, (DVec3::Y * (0.21 * u), DVec3::Y * (0.32 * u)), u)?;
    // Spokes from the hub to the inner edge of the ring.
    for out in ring(s.arms) {
        let (from, to) = (out * (0.08 * u), out * (major - minor));
        rod(b, (from, to), (0.014 * u, 0.012 * u), Surface::Trim)?;
    }
    // Habitat modules straddling the ring, jittered along it and in size.
    let mut j = rng.fork("modules", 0);
    let step = TAU / f64::from(s.modules.max(1));
    for i in 0..s.modules {
        let t = step * (f64::from(i) + j.range(-0.2, 0.2));
        let size = DVec3::new(0.1 * u, j.range(0.05, 0.085) * u, step * major * 0.6);
        slab(b, (around(t) * major, around(t)), size, Surface::Hull)?;
    }
    // Lit windows along the top of the ring.
    let n = (s.details * 60.0).round() as u32;
    for i in 0..n {
        let t = TAU * f64::from(i) / f64::from(n);
        let at = around(t) * major + DVec3::Y * (minor + 0.002 * u);
        slab(
            b,
            (at, around(t)),
            DVec3::new(0.03 * u, 0.004 * u, 0.012 * u),
            Surface::Window,
        )?;
    }
    if s.panels > 0.0 {
        let span = 0.22 * u * s.panels;
        for up in [1.0, -1.0] {
            panel_pair(b, DVec3::Y * (up * 0.1 * u), (span, 0.1 * u, 0.2 * u))?;
        }
    }
    Ok(())
}

/// A truss along X with habitat modules on both sides, radiators and big solar arrays.
pub(crate) fn spine(b: &mut MeshBuilder, s: &Spec, rng: &GenRng) -> Result<(), MeshError> {
    let u = s.size;
    slab(
        b,
        (DVec3::ZERO, DVec3::X),
        DVec3::new(u, 0.03 * u, 0.03 * u),
        Surface::Trim,
    )?;
    let mut j = rng.fork("modules", 0);
    for i in 0..s.modules {
        // Evenly spread along the middle 60 % of the truss, alternating sides.
        let f = (f64::from(i) + 0.5) / f64::from(s.modules);
        let x = (f - 0.5) * 0.6 * u;
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let (length, radius) = (j.range(0.12, 0.2) * u, j.range(0.025, 0.04) * u);
        let axis = DVec3::Z * side;
        let base = DVec3::new(x, 0.0, side * 0.015 * u);
        drum(
            b,
            (base + axis * (length * 0.5), axis),
            (length, radius),
            Surface::Hull,
        )?;
        port(
            b,
            (base + axis * length, axis),
            (0.02 * u, radius * 0.6),
            s.lights,
        )?;
        if s.details > 0.0 && j.chance(0.4 + 0.6 * s.details) {
            let at = base + axis * (length * 0.5) + DVec3::Y * (radius + 0.002 * u);
            slab(
                b,
                (at, DVec3::X),
                DVec3::new(0.02 * u, 0.004 * u, length * 0.6),
                Surface::Window,
            )?;
        }
    }
    if s.panels > 0.0 {
        // Two vertical arrays at the ends, each on its own boom.
        for side in [-1.0, 1.0] {
            let at = DVec3::new(side * 0.4 * u, 0.0, 0.0);
            let tall = 0.34 * u * s.panels;
            rod(
                b,
                (at, at + DVec3::Y * (0.5 * tall)),
                (0.006 * u, 0.006 * u),
                Surface::Trim,
            )?;
            slab(
                b,
                (at + DVec3::Y * (0.5 * tall), DVec3::X),
                DVec3::new(0.1 * u, tall, 0.004 * u),
                Surface::Trim,
            )?;
        }
    }
    // Radiators hang below the middle.
    let radiators = (s.details * 3.0).round() as u32;
    for i in 0..radiators {
        let z = (f64::from(i) - f64::from(radiators - 1) * 0.5) * 0.05 * u;
        let at = DVec3::new(0.0, -0.06 * u, z);
        slab(
            b,
            (at, DVec3::X),
            DVec3::new(0.16 * u, 0.1 * u, 0.004 * u),
            Surface::Trim,
        )?;
    }
    mast(b, (DVec3::Y * (0.015 * u), DVec3::Y * (0.08 * u)), u)?;
    // Navigation lights on the ends: red on the left (-X), green on the right (+X).
    if s.lights {
        block(
            b,
            DVec3::new(-0.49 * u, 0.0, 0.0),
            DVec3::splat(0.02 * u),
            Surface::Port,
        )?;
        block(
            b,
            DVec3::new(0.49 * u, 0.0, 0.0),
            DVec3::splat(0.02 * u),
            Surface::Starboard,
        )?;
    }
    Ok(())
}

/// A tall central drum with a spire and radial docking arms ending in glowing pods.
pub(crate) fn hub(b: &mut MeshBuilder, s: &Spec, rng: &GenRng) -> Result<(), MeshError> {
    let u = s.size;
    drum(
        b,
        (DVec3::ZERO, DVec3::Y),
        (0.3 * u, 0.12 * u),
        Surface::Hull,
    )?;
    drum(
        b,
        (DVec3::Y * (-0.22 * u), DVec3::Y),
        (0.14 * u, 0.07 * u),
        Surface::Trim,
    )?;
    rod(
        b,
        (DVec3::Y * (0.15 * u), DVec3::Y * (0.38 * u)),
        (0.03 * u, 0.006 * u),
        Surface::Trim,
    )?;
    block(
        b,
        DVec3::Y * (0.38 * u),
        DVec3::splat(0.015 * u),
        Surface::Beacon,
    )?;
    // Rings of windows around the drum.
    let rows = (s.details * 4.0).round() as u32;
    let per_row = 24;
    for row in 0..rows {
        let y = (f64::from(row) - f64::from(rows - 1) * 0.5) * 0.05 * u;
        for i in 0..per_row {
            let dir = around(TAU * f64::from(i) / f64::from(per_row));
            let at = dir * (0.12 * u) + DVec3::Y * y;
            slab(
                b,
                (at, dir),
                DVec3::new(0.006 * u, 0.012 * u, 0.02 * u),
                Surface::Window,
            )?;
        }
    }
    let mut j = rng.fork("arms", 0);
    for (i, out) in ring(s.arms).into_iter().enumerate() {
        let i = i as u32;
        let len = j.range(0.36, 0.44) * u;
        let tip = out * len;
        rod(
            b,
            (out * (0.1 * u), tip),
            (0.02 * u, 0.018 * u),
            Surface::Trim,
        )?;
        // A docking pod across the end of the arm; the glowing mouth faces up.
        drum(b, (tip, DVec3::Y), (0.08 * u, 0.05 * u), Surface::Hull)?;
        port(
            b,
            (tip + DVec3::Y * (0.04 * u), DVec3::Y),
            (0.03 * u, 0.03 * u),
            s.lights,
        )?;
        // Habitat modules strung along the arms, `modules` in all, shared out round-robin.
        let count = s.modules / s.arms + u32::from(i < s.modules % s.arms);
        for k in 0..count {
            let f = 0.3 + 0.5 * (f64::from(k) + 0.5) / f64::from(count);
            let height = j.range(0.06, 0.1) * u;
            drum(
                b,
                (out * (len * f), DVec3::Y),
                (height, 0.03 * u),
                Surface::Hull,
            )?;
        }
    }
    if s.panels > 0.0 {
        panel_pair(
            b,
            DVec3::Y * (-0.22 * u),
            (0.2 * u * s.panels, 0.08 * u, 0.14 * u),
        )?;
    }
    Ok(())
}
