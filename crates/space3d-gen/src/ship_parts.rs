//! Ship add-ons: wings, engines and the bridge. Everything off the centre line is pushed as a
//! pair (the part and its mirror image) so the ship stays symmetric left/right.

use glam::{DMat4, DVec2, DVec3};
use space3d_mesh::primitives::{cuboid, cylinder};
use space3d_mesh::{HalfEdgeMesh, MeshError};

use crate::parts::MeshBuilder;
use crate::rng::GenRng;
use crate::ship_hull::Hull;
use crate::surface::Surface;

/// Wing planform families (the `wings` choice of the ship generator).
pub(crate) const WINGS: &[&str] = &["none", "straight", "swept", "delta"];

/// Adds `mesh` at `transform` and its mirror image across the `X = 0` plane.
pub(crate) fn push_pair(builder: &mut MeshBuilder, mesh: &HalfEdgeMesh, transform: DMat4) {
    push_pair_as(builder, mesh, transform, Surface::Hull);
}

/// Like [`push_pair`], labelling both parts as `surface`.
pub(crate) fn push_pair_as(
    builder: &mut MeshBuilder,
    mesh: &HalfEdgeMesh,
    transform: DMat4,
    surface: Surface,
) {
    builder.push_as(mesh, transform, surface);
    builder.push_as(
        mesh,
        DMat4::from_scale(DVec3::new(-1.0, 1.0, 1.0)) * transform,
        surface,
    );
}

/// A convex outline in the `XZ` plane extruded from `y0` to `y1`, faces oriented outward.
fn prism(outline: &[DVec2], y0: f64, y1: f64) -> Result<HalfEdgeMesh, MeshError> {
    let n = outline.len() as u32;
    let mut outline = outline.to_vec();
    // Twice the signed area: positive when counter-clockwise in (x, z), i.e. facing down.
    let area2: f64 = (0..outline.len())
        .map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
            a.x * b.y - b.x * a.y
        })
        .sum();
    if area2 > 0.0 {
        outline.reverse();
    }
    let positions: Vec<DVec3> = [y0, y1]
        .iter()
        .flat_map(|&y| outline.iter().map(move |p| DVec3::new(p.x, y, p.y)))
        .collect();
    let mut faces: Vec<Vec<u32>> = vec![(n..2 * n).collect(), (0..n).rev().collect()];
    for i in 0..n {
        let j = (i + 1) % n;
        faces.push(vec![i, j, n + j, n + i]);
    }
    HalfEdgeMesh::from_polygons(&positions, &faces)
}

/// One pair of wings of the given planform; `none` adds nothing. Returns the centre of the
/// right-hand wing tip, where a navigation light goes.
pub(crate) fn wings(
    builder: &mut MeshBuilder,
    hull: &Hull,
    kind: &str,
    span: f64,
    rng: &GenRng,
) -> Result<Option<DVec3>, MeshError> {
    let (lead_sweep_deg, tip_ratio): (f64, f64) = match kind {
        "straight" => (0.0, 0.7),
        "swept" => (40.0, 0.35),
        "delta" => (62.0, 0.08),
        _ => return Ok(None),
    };
    let mut r = rng.fork("wings", 0);
    let length = hull.sections[hull.sections.len() - 1].z - hull.sections[0].z;
    let at = hull.at(r.range(0.15, 0.55));
    let chord = length * r.range(0.22, 0.38);
    let span = span * length * 0.5;
    // The root starts inside the hull; the tip is `span` beyond the hull side.
    let (root, tip) = (at.hw * 0.5, at.hw + span);
    let tip_chord = (chord * tip_ratio).max(length * 0.01);
    let lead_root = at.z + chord * 0.5;
    let lead_tip = lead_root - span * lead_sweep_deg.to_radians().tan();
    let outline = [
        DVec2::new(root, lead_root),
        DVec2::new(tip, lead_tip),
        DVec2::new(tip, lead_tip - tip_chord),
        DVec2::new(root, lead_root - chord),
    ];
    let thick = ((at.top - at.bottom) * r.range(0.1, 0.18)).max(length * 0.008);
    let y = at.bottom + (at.top - at.bottom) * r.range(0.15, 0.6);
    push_pair(
        builder,
        &prism(&outline, y - thick * 0.5, y + thick * 0.5)?,
        DMat4::IDENTITY,
    );
    Ok(Some(DVec3::new(tip, y, lead_tip - tip_chord * 0.5)))
}

/// `count` engines in a row across the tail: the middle one on the centre line when odd.
pub(crate) fn engines(
    builder: &mut MeshBuilder,
    hull: &Hull,
    count: u64,
    size: f64,
    rng: &GenRng,
) -> Result<(), MeshError> {
    let tail = hull.sections[0];
    let slot = tail.hw * 2.0 * 0.9 / count as f64;
    let height = tail.top - tail.bottom;
    let radius = (slot * 0.5 * size).min(height * 0.6);
    let mut r = rng.fork("engines", 0);
    let length = (hull.sections[hull.sections.len() - 1].z - tail.z) * 0.14 * r.range(0.8, 1.2);
    let nozzle = cylinder(radius * 1.15, length * 0.3, 16)?;
    let body = cylinder(radius, length, 16)?;
    let ring = cylinder(radius * 1.3, length * 0.06, 16)?;
    let glow = cylinder(radius * 0.9, length * 0.03, 16)?;
    let along_z = DMat4::from_rotation_x(std::f64::consts::FRAC_PI_2);
    let y = (tail.top + tail.bottom) * 0.5;
    for k in 0..count {
        // `(k - (count - 1) / 2)` is exact in binary, so engine k and count-1-k mirror exactly.
        let x = (k as f64 - (count - 1) as f64 * 0.5) * slot;
        if x < 0.0 {
            continue; // Added as the mirror of its partner on the right.
        }
        let place = |dz: f64| DMat4::from_translation(DVec3::new(x, y, tail.z + dz)) * along_z;
        let parts = [
            (&body, place(length * 0.1), Surface::Hull),
            (&nozzle, place(-length * 0.4), Surface::Trim),
            (&ring, place(-length * 0.26), Surface::Trim),
            // Just past the nozzle's end (at -0.55 length) so it shows from behind.
            (&glow, place(-length * 0.555), Surface::Glow),
        ];
        for (mesh, at, surface) in parts {
            if x == 0.0 {
                builder.push_as(mesh, at, surface);
            } else {
                push_pair_as(builder, mesh, at, surface);
            }
        }
    }
    Ok(())
}

/// A bridge block sunk into the top of the hull, on the centre line.
pub(crate) fn bridge(
    builder: &mut MeshBuilder,
    hull: &Hull,
    rng: &GenRng,
) -> Result<(), MeshError> {
    let mut r = rng.fork("bridge", 0);
    let at = hull.at(r.range(0.35, 0.65));
    let total = hull.sections[hull.sections.len() - 1].z - hull.sections[0].z;
    let size = DVec3::new(
        at.hw * r.range(0.6, 0.9),
        (at.top - at.bottom) * r.range(0.3, 0.5),
        total * r.range(0.1, 0.18),
    );
    // Sunk by a quarter of its height so it cannot float over a sloping or lumpy hull.
    let centre = DVec3::new(0.0, at.top + size.y * 0.25, at.z);
    builder.push(&cuboid(size)?, DMat4::from_translation(centre));
    // A lit viewport strip across the front, half sunk into the block.
    let depth = total * 0.012;
    let strip = cuboid(DVec3::new(size.x * 0.8, size.y * 0.3, depth))?;
    let front = DVec3::new(0.0, centre.y + size.y * 0.1, at.z + size.z * 0.5);
    builder.push_as(&strip, DMat4::from_translation(front), Surface::Window);
    Ok(())
}
