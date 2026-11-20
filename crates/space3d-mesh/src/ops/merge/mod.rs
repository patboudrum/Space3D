//! Regrouping the triangles of a boolean result into as few **convex** polygons as possible
//! (ADR-0149).
//!
//! Three steps, each one exact up to a relative tolerance of `1e-9`:
//! 1. [`regions`] cuts the triangles into maximal coplanar regions and gives a region whose
//!    outline is one convex loop a **single** polygon (its interior vertices disappear);
//! 2. a concave region is re-triangulated from its outline (ear clipping) and cut into few convex
//!    pieces ([`concave`]); a region with holes first joins them to the outline by bridges
//!    ([`bridge`], ADR-0155); a region pinched on itself goes through [`greedy`], which merges
//!    neighbours as long as the result stays convex. The better of the two is kept;
//! 3. [`straight`] drops the vertices lying on a straight line between their two neighbours, when
//!    only two faces meet there (so no T-junction can appear).

mod bridge;
mod concave;
mod greedy;
mod regions;
mod straight;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_corners;
#[cfg(test)]
mod tests_holes;

use glam::DVec3;

pub(super) use greedy::merge_coplanar;

/// Relative tolerance of every flatness / alignment test.
const TOL: f64 = 1e-9;

/// Regroups `triangles` (counter-clockwise, indices into `positions`) into convex polygons and
/// removes the aligned vertices that no other face needs. The surface does not change.
pub(super) fn merge_faces(positions: &[DVec3], triangles: &[Vec<u32>]) -> Vec<Vec<u32>> {
    let mut faces = regions::merge(positions, triangles);
    straight::remove_aligned(positions, &mut faces);
    faces
}

/// Area vector (normal × twice the area) of a polygon, by Newell's method. Computed relative to
/// the first vertex so that distant, small faces keep their precision.
pub(super) fn area_vector(positions: &[DVec3], face: &[u32]) -> DVec3 {
    let p0 = positions[face[0] as usize];
    let p = |i: usize| positions[face[i % face.len()] as usize] - p0;
    (1..face.len() - 1).map(|i| p(i).cross(p(i + 1))).sum()
}
