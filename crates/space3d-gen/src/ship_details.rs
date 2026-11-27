//! Ship surface details (P3.4): raised panels, lit windows, antennas and navigation lights.
//!
//! Everything is built on the hull's own quads, so details sit on the skin whatever the
//! silhouette. Off-axis details are pushed as a mirrored pair (see `ship_parts::push_pair_as`),
//! on-axis ones are exactly symmetric by construction.

use glam::{DMat4, DVec3};
use space3d_mesh::primitives::cuboid;
use space3d_mesh::{HalfEdgeMesh, MeshError};

use crate::parts::MeshBuilder;
use crate::rng::GenRng;
use crate::ship_hull::Hull;
use crate::ship_parts::push_pair_as;
use crate::surface::Surface;

/// Index of the top face and of the right-hand side face in a hull ring (see `Section::ring`).
pub(crate) const TOP: usize = 0;
pub(crate) const SIDE: usize = 6;

/// Twice the vector area of a polygon.
fn area_vector(points: &[DVec3]) -> DVec3 {
    (0..points.len())
        .map(|i| points[i].cross(points[(i + 1) % points.len()]))
        .sum()
}

/// A box standing on a quad of the skin: the quad shrunk about its centre by `shrink`, sunk
/// `sink` below the surface and raised `lift` above it. `None` for a degenerate quad.
pub(crate) fn plate(
    corners: [DVec3; 4],
    shrink: f64,
    sink: f64,
    lift: f64,
) -> Result<Option<HalfEdgeMesh>, MeshError> {
    let centre = corners.iter().sum::<DVec3>() / 4.0;
    let mut n = area_vector(&corners);
    if n.length() < 1e-9 {
        return Ok(None);
    }
    n = n.normalize();
    // Outward = away from the hull axis (the Z axis), which every quad's centre is off.
    if n.dot(centre - DVec3::new(0.0, 0.0, centre.z)) < 0.0 {
        n = -n;
    }
    let mut base = corners.map(|p| centre + (p - centre) * shrink - n * sink);
    if area_vector(&base).dot(n) < 0.0 {
        base.reverse(); // Counter-clockwise seen from outside.
    }
    let top = base.map(|p| p + n * (sink + lift));
    let positions: Vec<DVec3> = base.iter().chain(top.iter()).copied().collect();
    let mut faces: Vec<Vec<u32>> = vec![vec![4, 5, 6, 7], vec![3, 2, 1, 0]];
    for k in 0..4u32 {
        let j = (k + 1) % 4;
        faces.push(vec![k, j, 4 + j, 4 + k]);
    }
    HalfEdgeMesh::from_polygons(&positions, &faces).map(Some)
}

/// The corners of the hull quad between sections `i` and `i + 1`, ring face `j`.
pub(crate) fn quad(hull: &Hull, i: usize, j: usize) -> [DVec3; 4] {
    let (a, b) = (hull.sections[i].ring(), hull.sections[i + 1].ring());
    [a[j], a[(j + 1) % 8], b[(j + 1) % 8], b[j]]
}

/// Raised panels on the top and the sides, each hull quad getting one with probability
/// `density`; side panels come in left/right pairs.
pub(crate) fn panels(
    builder: &mut MeshBuilder,
    hull: &Hull,
    density: f64,
    rng: &GenRng,
) -> Result<(), MeshError> {
    let length = hull.sections[hull.sections.len() - 1].z - hull.sections[0].z;
    for i in 0..hull.sections.len() - 1 {
        for j in [TOP, SIDE] {
            let mut r = rng.fork("panel", (i * 8 + j) as u64);
            let (keep, shrink, lift) = (
                r.chance(density),
                r.range(0.6, 0.92),
                length * 0.003 * r.range(0.6, 1.4),
            );
            if !keep {
                continue;
            }
            if let Some(mesh) = plate(quad(hull, i, j), shrink, lift, lift)? {
                if j == TOP {
                    builder.push_as(&mesh, DMat4::IDENTITY, Surface::Trim);
                } else {
                    push_pair_as(builder, &mesh, DMat4::IDENTITY, Surface::Trim);
                }
            }
        }
    }
    Ok(())
}

/// Rows of small lit windows along both flanks.
pub(crate) fn windows(
    builder: &mut MeshBuilder,
    hull: &Hull,
    density: f64,
    rng: &GenRng,
) -> Result<(), MeshError> {
    if density <= 0.0 {
        return Ok(());
    }
    let length = hull.sections[hull.sections.len() - 1].z - hull.sections[0].z;
    for i in 0..hull.sections.len() - 1 {
        let q = quad(hull, i, SIDE);
        let mut r = rng.fork("windows", i as u64);
        let columns = (((q[3] - q[0]).length() / (length * 0.022)) as u32).clamp(1, 8);
        let row_v = r.range(0.55, 0.85);
        for c in 0..columns {
            let (keep, height) = (r.chance(0.3 + 0.65 * density), r.range(0.05, 0.1));
            let u = (c as f64 + 0.5) / columns as f64;
            let half_u = 0.5 / columns as f64 * 0.55;
            if !keep {
                continue;
            }
            // Bilinear point of the flank: `u` along the hull, `v` from bottom to top.
            let at = |u: f64, v: f64| q[0].lerp(q[1], v).lerp(q[3].lerp(q[2], v), u);
            let corners = [
                at(u - half_u, row_v - height),
                at(u - half_u, row_v + height),
                at(u + half_u, row_v + height),
                at(u + half_u, row_v - height),
            ];
            if let Some(mesh) = plate(corners, 1.0, length * 0.002, length * 0.0055)? {
                push_pair_as(builder, &mesh, DMat4::IDENTITY, Surface::Window);
            }
        }
    }
    Ok(())
}

/// `count` masts on the centre line, each ending in a beacon.
pub(crate) fn antennas(
    builder: &mut MeshBuilder,
    hull: &Hull,
    count: u64,
    rng: &GenRng,
) -> Result<(), MeshError> {
    let length = hull.sections[hull.sections.len() - 1].z - hull.sections[0].z;
    let w = length * 0.004;
    for k in 0..count {
        let mut r = rng.fork("antenna", k);
        let at = hull.at(r.range(0.1, 0.7));
        let height = length * r.range(0.06, 0.14);
        // Sunk by a few widths so it cannot float over a sloping hull.
        let base = at.top - w * 2.0;
        builder.push_as(
            &cuboid(DVec3::new(w, height, w))?,
            DMat4::from_translation(DVec3::new(0.0, base + height * 0.5, at.z)),
            Surface::Trim,
        );
        builder.push_as(
            &cuboid(DVec3::splat(w * 2.2))?,
            DMat4::from_translation(DVec3::new(0.0, base + height, at.z)),
            Surface::Beacon,
        );
    }
    Ok(())
}

/// A red light on the port (`+X`) side and a green one on the starboard side, centred on `at`
/// (`at.x > 0`).
pub(crate) fn nav_lights(
    builder: &mut MeshBuilder,
    hull: &Hull,
    at: DVec3,
) -> Result<(), MeshError> {
    let length = hull.sections[hull.sections.len() - 1].z - hull.sections[0].z;
    let light = cuboid(DVec3::splat(length * 0.012))?;
    let place = DMat4::from_translation(at);
    builder.push_as(&light, place, Surface::Port);
    builder.push_as(
        &light,
        DMat4::from_scale(DVec3::new(-1.0, 1.0, 1.0)) * place,
        Surface::Starboard,
    );
    Ok(())
}
