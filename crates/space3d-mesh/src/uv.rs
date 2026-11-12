//! Triplanar (box) UV projection.
//!
//! Every face is projected on the plane perpendicular to the axis its normal points along the
//! most, so a UV never needs a stored attribute: it is a pure function of a point and the normal
//! of its face. Coordinates are in object-local units (one UV unit = one local unit), which a
//! material then scales. The projection is oriented so that the texture reads the right way up
//! and is never mirrored, seen from outside the surface.

use glam::DVec3;

/// UV of `position` on a face with the given `normal` (need not be normalised).
///
/// The dominant axis of the normal picks the projection plane (ties go to Y, then X, then Z; a
/// null or non-finite normal projects along Y). Looking at the face from outside, with Y up for
/// side faces and -Z up for the top face, `u` grows to the right and `v` upwards.
pub fn triplanar_uv(position: DVec3, normal: DVec3) -> [f32; 2] {
    let (ax, ay, az) = (normal.x.abs(), normal.y.abs(), normal.z.abs());
    let (u, v) = if ay >= ax && ay >= az || !(ax.is_finite() && ay.is_finite() && az.is_finite()) {
        // Top (+Y) looks down with -Z up; the bottom looks up with +Z up.
        let up = if normal.y < 0.0 { 1.0 } else { -1.0 };
        (position.x, position.z * up)
    } else if ax >= az {
        let side = if normal.x < 0.0 { 1.0 } else { -1.0 };
        (position.z * side, position.y)
    } else {
        let side = if normal.z < 0.0 { -1.0 } else { 1.0 };
        (position.x * side, position.y)
    };
    [u as f32, v as f32]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_axis_projects_on_its_own_plane() {
        let p = DVec3::new(1.0, 2.0, 3.0);
        assert_eq!(triplanar_uv(p, DVec3::Z), [1.0, 2.0]);
        assert_eq!(triplanar_uv(p, DVec3::NEG_Z), [-1.0, 2.0]);
        assert_eq!(triplanar_uv(p, DVec3::X), [-3.0, 2.0]);
        assert_eq!(triplanar_uv(p, DVec3::NEG_X), [3.0, 2.0]);
        assert_eq!(triplanar_uv(p, DVec3::Y), [1.0, -3.0]);
        assert_eq!(triplanar_uv(p, DVec3::NEG_Y), [1.0, 3.0]);
    }

    #[test]
    fn degenerate_normals_do_not_panic() {
        let p = DVec3::ONE;
        assert_eq!(triplanar_uv(p, DVec3::ZERO), [1.0, -1.0]);
        assert_eq!(triplanar_uv(p, DVec3::new(f64::NAN, 0.0, 1.0)), [1.0, -1.0]);
        assert_eq!(triplanar_uv(p, DVec3::splat(f64::INFINITY)), [1.0, -1.0]);
    }

    #[test]
    fn ties_are_broken_deterministically() {
        let p = DVec3::new(1.0, 2.0, 3.0);
        let diagonal = DVec3::ONE.normalize();
        assert_eq!(triplanar_uv(p, diagonal), triplanar_uv(p, DVec3::Y));
        let xz = DVec3::new(1.0, 0.0, 1.0).normalize();
        assert_eq!(triplanar_uv(p, xz), triplanar_uv(p, DVec3::X));
    }
}
