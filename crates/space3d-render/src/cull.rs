//! Visibility and level-of-detail maths for instanced objects, on the CPU in f64.

use glam::DVec3;

use crate::camera::Camera;

/// The camera as the culling and LOD tests need it.
pub(crate) struct View {
    eye: DVec3,
    right: DVec3,
    up: DVec3,
    forward: DVec3,
    tan_x: f64,
    tan_y: f64,
    near: f64,
    /// Pixels covered by one world unit at distance 1.
    pixels_per_unit: f64,
}

impl View {
    pub fn new(camera: &Camera, size: [u32; 2]) -> Self {
        let (right, up, forward) = camera.basis_f64();
        let tan_y = (camera.fov_y * 0.5).tan();
        let aspect = f64::from(size[0]) / f64::from(size[1].max(1));
        Self {
            eye: camera.eye(),
            right,
            up,
            forward,
            tan_x: tan_y * aspect,
            tan_y,
            near: camera.near(),
            pixels_per_unit: f64::from(size[1].max(1)) * 0.5 / tan_y,
        }
    }

    /// World position `p` relative to the eye, in f32 (the precision the GPU works in).
    pub fn relative(&self, p: DVec3) -> glam::Vec3 {
        (p - self.eye).as_vec3()
    }

    /// Like [`Self::pixel_size`] without the frustum test, from the distance to the eye: for what
    /// is out of view but still matters, such as shadow casters.
    pub fn pixel_size_anywhere(&self, centre: DVec3, radius: f64) -> f64 {
        let distance = (centre - self.eye).length();
        2.0 * radius * self.pixels_per_unit / distance.max(self.near).max(radius)
    }

    /// `None` if the sphere (`centre`, `radius`, world space) is entirely outside the view
    /// frustum; otherwise the diameter in pixels it covers on screen (an upper estimate, from the
    /// distance along the view axis).
    pub fn pixel_size(&self, centre: DVec3, radius: f64) -> Option<f64> {
        let rel = centre - self.eye;
        let z = rel.dot(self.forward);
        if z + radius < self.near {
            return None;
        }
        // Side planes: a sphere is outside when it is farther than `radius` from the plane.
        let (x, y) = (rel.dot(self.right).abs(), rel.dot(self.up).abs());
        let margin_x = radius * self.tan_x.hypot(1.0);
        let margin_y = radius * self.tan_y.hypot(1.0);
        if x - z * self.tan_x > margin_x || y - z * self.tan_y > margin_y {
            return None;
        }
        Some(2.0 * radius * self.pixels_per_unit / z.max(self.near).max(radius))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> View {
        // Default camera, 90 degrees vertical field would make the maths too round: use it as is.
        View::new(&Camera::default(), [200, 100])
    }

    #[test]
    fn what_is_in_front_is_seen_and_what_is_behind_is_not() {
        let v = view();
        let ahead = v.eye + v.forward * 20.0;
        assert!(v.pixel_size(ahead, 1.0).is_some());
        assert!(v.pixel_size(v.eye - v.forward * 20.0, 1.0).is_none());
    }

    #[test]
    fn side_planes_cull_far_to_the_side_but_keep_a_straddling_sphere() {
        let v = view();
        let ahead = v.eye + v.forward * 10.0;
        assert!(v.pixel_size(ahead + v.right * 1000.0, 1.0).is_none());
        assert!(v.pixel_size(ahead - v.up * 1000.0, 1.0).is_none());
        // Centre just outside the frustum edge but within one radius of it: still drawn.
        let edge = 10.0 * v.tan_x;
        assert!(v.pixel_size(ahead + v.right * (edge + 0.5), 1.0).is_some());
    }

    #[test]
    fn pixel_size_halves_when_the_distance_doubles() {
        let v = view();
        let near = v.pixel_size(v.eye + v.forward * 50.0, 1.0).unwrap();
        let far = v.pixel_size(v.eye + v.forward * 100.0, 1.0).unwrap();
        assert!((near / far - 2.0).abs() < 1e-9);
    }

    #[test]
    fn pixel_size_matches_the_projection() {
        let v = view();
        // Height 100 px, vertical half-angle tan_y: a sphere of radius = distance * tan_y spans
        // the whole height.
        let d = 40.0;
        let size = v.pixel_size(v.eye + v.forward * d, d * v.tan_y).unwrap();
        assert!((size - 100.0).abs() < 1e-6, "{size}");
    }

    #[test]
    fn a_sphere_around_the_eye_is_visible_and_finite() {
        let v = view();
        let size = v.pixel_size(v.eye, 5.0).unwrap();
        assert!(size.is_finite() && size > 0.0);
    }
}
