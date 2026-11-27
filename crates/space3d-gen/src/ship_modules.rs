//! Ship modular structure (E10.5b): collars between the hull's modules, dense hatches and vents
//! on the skin, landing legs and side pods. All of it is optional (every count / density
//! defaults to zero, so a ship made before these existed is unchanged) and built from the hull's
//! own sections and quads, so it follows any silhouette. Off-axis parts come as mirrored pairs.

use glam::{DMat4, DVec3};
use space3d_mesh::MeshError;
use space3d_mesh::primitives::{cuboid, cylinder};

use crate::parts::MeshBuilder;
use crate::rng::GenRng;
use crate::ship_details::{SIDE, TOP, plate, quad};
use crate::ship_hull::{Hull, Section};
use crate::ship_parts::{push_pair, push_pair_as};
use crate::surface::Surface;

fn length(hull: &Hull) -> f64 {
    hull.sections[hull.sections.len() - 1].z - hull.sections[0].z
}

/// Tallest cross-section of the hull.
fn max_height(hull: &Hull) -> f64 {
    hull.sections
        .iter()
        .map(|s| s.top - s.bottom)
        .fold(0.0, f64::max)
}

/// `count` collars: a short, slightly fatter ring around the hull, evenly spread (with a little
/// jitter) along it, so the hull reads as bolted-together modules.
pub(crate) fn collars(
    builder: &mut MeshBuilder,
    hull: &Hull,
    count: u64,
    rng: &GenRng,
) -> Result<(), MeshError> {
    let total = length(hull);
    for k in 0..count {
        let mut r = rng.fork("collar", k);
        let t = ((k + 1) as f64 + r.range(-0.15, 0.15)) / (count + 1) as f64;
        let s = hull.at(t.clamp(0.02, 0.98));
        let grow = |section: Section, dz: f64| Section {
            z: section.z + dz,
            hw: section.hw * 1.05,
            top: section.top + (section.top - section.bottom) * 0.03,
            bottom: section.bottom - (section.top - section.bottom) * 0.03,
            ..section
        };
        let half = total * 0.008 * r.range(0.8, 1.4);
        let ring = Hull {
            sections: vec![grow(s, -half), grow(s, half)],
        };
        builder.push_as(&ring.mesh()?, DMat4::IDENTITY, Surface::Trim);
    }
    Ok(())
}

/// A point of the quad `q` (corners in order) at `(u, v)` in `0..=1`: `u` runs along the hull
/// (`q[0]` to `q[3]`), `v` around it (`q[0]` to `q[1]`).
fn at_uv(q: &[DVec3; 4], u: f64, v: f64) -> DVec3 {
    let (a, b) = (q[0].lerp(q[3], u), q[1].lerp(q[2], u));
    a.lerp(b, v)
}

/// Hatches, vents and boxes: every top and side hull quad is cut into a grid and each cell may
/// carry a flat plate of its own height. `density` in `0..=1`.
pub(crate) fn hatches(
    builder: &mut MeshBuilder,
    hull: &Hull,
    density: f64,
    rng: &GenRng,
) -> Result<(), MeshError> {
    if density <= 0.0 {
        return Ok(());
    }
    let total = length(hull);
    let cell = total * 0.035;
    for i in 0..hull.sections.len() - 1 {
        for j in [TOP, SIDE] {
            let q = quad(hull, i, j);
            let columns = (((q[3] - q[0]).length() / cell).round() as u32).clamp(1, 7);
            // The top quad straddles the centre line: only its right half (`v` in `0..=0.5`) is
            // cut, and every plate is mirrored, so the ship stays symmetric.
            let span = if j == TOP { 0.5 } else { 1.0 };
            let rows = (((q[1] - q[0]).length() * span / cell).round() as u32).clamp(1, 7);
            let mut r = rng.fork("hatch", (i * 8 + j) as u64);
            for c in 0..columns {
                for w in 0..rows {
                    let (keep, shrink, tall, trim) = (
                        r.chance(density * 0.6),
                        r.range(0.5, 0.9),
                        r.chance(0.15),
                        r.chance(0.5),
                    );
                    if !keep {
                        continue;
                    }
                    let (u0, u1) = (c as f64 / columns as f64, (c + 1) as f64 / columns as f64);
                    let (v0, v1) = (
                        span * w as f64 / rows as f64,
                        span * (w + 1) as f64 / rows as f64,
                    );
                    let corners = [
                        at_uv(&q, u0, v0),
                        at_uv(&q, u0, v1),
                        at_uv(&q, u1, v1),
                        at_uv(&q, u1, v0),
                    ];
                    let lift = total
                        * 0.003
                        * if tall {
                            r.range(2.5, 5.0)
                        } else {
                            r.range(0.5, 1.3)
                        };
                    let Some(mesh) = plate(corners, shrink, lift * 0.5, lift)? else {
                        continue;
                    };
                    let surface = if trim { Surface::Trim } else { Surface::Hull };
                    push_pair_as(builder, &mesh, DMat4::IDENTITY, surface);
                }
            }
        }
    }
    Ok(())
}

/// `count` pairs of landing legs under the hull: a splayed pylon ending in a flat foot pad, so
/// the ship can stand on the ground (the lowest point of the mesh is a pad).
pub(crate) fn legs(
    builder: &mut MeshBuilder,
    hull: &Hull,
    count: u64,
    rng: &GenRng,
) -> Result<(), MeshError> {
    let total = length(hull);
    let drop = max_height(hull) * 0.5;
    let splay = 0.2_f64;
    for k in 0..count {
        let mut r = rng.fork("leg", k);
        let t = if count == 1 {
            0.5
        } else {
            0.2 + 0.6 * k as f64 / (count - 1) as f64
        };
        let s = hull.at(t + r.range(-0.02, 0.02));
        let thick = (s.hw * 0.3).max(total * 0.012);
        let depth = total * r.range(0.045, 0.065);
        let top = DVec3::new(s.hw * 0.65, s.bottom + drop * 0.08, s.z);
        let tilt = DMat4::from_rotation_z(splay);
        let pylon = cuboid(DVec3::new(thick, drop, depth))?;
        let pad = cuboid(DVec3::new(thick * 2.0, drop * 0.06, depth * 1.8))?;
        let foot = top + tilt.transform_vector3(DVec3::new(0.0, -drop, 0.0));
        push_pair(
            builder,
            &pylon,
            DMat4::from_translation(top)
                * tilt
                * DMat4::from_translation(DVec3::new(0.0, -drop * 0.5, 0.0)),
        );
        push_pair(
            builder,
            &pad,
            DMat4::from_translation(foot - DVec3::new(0.0, drop * 0.03, 0.0)),
        );
    }
    Ok(())
}

/// `count` rows (`1..=2`) of cylindrical pods along both flanks, half sunk into the hull.
pub(crate) fn pods(
    builder: &mut MeshBuilder,
    hull: &Hull,
    count: u64,
    rng: &GenRng,
) -> Result<(), MeshError> {
    if count == 0 {
        return Ok(());
    }
    let total = length(hull);
    let mut r = rng.fork("pods", 0);
    let t = r.range(0.4, 0.6);
    let s = hull.at(t);
    let radius = (s.hw * 0.42).min((s.top - s.bottom) * 0.3);
    let long = total * r.range(0.28, 0.4);
    let body = cylinder(radius, long, 20)?;
    let band = cylinder(radius * 1.08, long * 0.05, 20)?;
    let cap = cylinder(radius * 0.8, long * 0.04, 20)?;
    let along_z = DMat4::from_rotation_x(std::f64::consts::FRAC_PI_2);
    let mid = (s.top + s.bottom) * 0.5;
    for row in 0..count.min(2) {
        let (x, y) = (s.hw + radius * 0.55, mid - row as f64 * radius * 2.15);
        let place = |dz: f64| DMat4::from_translation(DVec3::new(x, y, s.z + dz)) * along_z;
        push_pair_as(builder, &body, place(0.0), Surface::Hull);
        push_pair_as(builder, &band, place(long * 0.2), Surface::Trim);
        push_pair_as(builder, &band, place(-long * 0.2), Surface::Trim);
        push_pair_as(builder, &cap, place(-long * 0.52), Surface::Trim);
    }
    Ok(())
}
