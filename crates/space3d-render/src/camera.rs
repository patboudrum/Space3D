//! Orbit camera. All state is `f64`; only camera-relative `f32` values ever reach the GPU, so
//! scenes stay jitter-free far from the origin (see `docs/ARCHITECTURE.md`, large-scale scenes).

use glam::{DVec3, Mat4, Vec3, camera::rh};

/// Radians of rotation per dragged pixel.
const ORBIT_SPEED: f64 = 0.005;
/// Zoom factor exponent per scrolled point.
const ZOOM_SPEED: f64 = 0.0015;
/// Closest / farthest orbit distance, in world units.
const DISTANCE_RANGE: (f64, f64) = (1e-3, 1e12);
/// Share of the view left around a framed box.
const FRAME_MARGIN: f64 = 1.15;
/// Pitch is kept this far from the poles (radians) to avoid a degenerate up vector.
const POLE_MARGIN: f64 = 0.01;

/// Turntable camera looking at `target` from `distance`, Y up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// Point the camera orbits around.
    pub target: DVec3,
    /// Distance from the target.
    pub distance: f64,
    /// Rotation around the Y axis (radians); 0 looks down -Z.
    pub yaw: f64,
    /// Elevation above the XZ plane (radians), clamped away from the poles.
    pub pitch: f64,
    /// Vertical field of view (radians).
    pub fov_y: f64,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            target: DVec3::new(0.0, 1.0, 0.0),
            distance: 7.0,
            yaw: 0.6,
            pitch: 0.45,
            fov_y: 45f64.to_radians(),
        }
    }
}

impl Camera {
    /// Back to the default framing.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Looks at the middle of the box `(min, max)` from far enough for its bounding sphere to fit
    /// the view (a little margin around), keeping the viewing direction. `aspect` is width over
    /// height. A box that is not finite changes nothing.
    pub fn frame_bounds(&mut self, (min, max): (DVec3, DVec3), aspect: f64) {
        let centre = (min + max) * 0.5;
        let radius = (max - min).length() * 0.5;
        if !centre.is_finite() || !radius.is_finite() {
            return;
        }
        let half_v = self.fov_y * 0.5;
        let half_h = (half_v.tan() * aspect.max(1e-3)).atan();
        self.target = centre;
        self.distance = (radius * FRAME_MARGIN / half_v.min(half_h).sin())
            .clamp(DISTANCE_RANGE.0, DISTANCE_RANGE.1);
    }

    /// Stands at `eye` looking along `forward` (any length; roll is dropped, the orbit camera has
    /// none). The orbit target goes `look_at`'s depth in front of the eye when that point is in
    /// front of it, else the current orbit distance. A non-finite or zero input changes nothing.
    pub fn look_from(&mut self, eye: DVec3, forward: DVec3, look_at: Option<DVec3>) {
        let forward = forward.normalize_or_zero();
        if !eye.is_finite() || forward == DVec3::ZERO {
            return;
        }
        let depth = look_at
            .map(|point| (point - eye).dot(forward))
            .filter(|depth| depth.is_finite() && *depth > DISTANCE_RANGE.0)
            .unwrap_or(self.distance)
            .clamp(DISTANCE_RANGE.0, DISTANCE_RANGE.1);
        let limit = std::f64::consts::FRAC_PI_2 - POLE_MARGIN;
        self.pitch = (-forward.y).asin().clamp(-limit, limit);
        self.yaw = (-forward.x).atan2(-forward.z);
        self.distance = depth;
        // Rebuilt from the angles so that a clamped pitch keeps the eye where it was asked.
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        self.target = eye - DVec3::new(cp * sy, sp, cp * cy) * depth;
    }

    /// Rotates around the target by a mouse drag in pixels.
    pub fn orbit(&mut self, dx: f64, dy: f64) {
        let limit = std::f64::consts::FRAC_PI_2 - POLE_MARGIN;
        self.yaw -= dx * ORBIT_SPEED;
        self.pitch = (self.pitch + dy * ORBIT_SPEED).clamp(-limit, limit);
    }

    /// Slides the target in the view plane by a drag in pixels (`viewport_height` in pixels).
    pub fn pan(&mut self, dx: f64, dy: f64, viewport_height: f64) {
        let per_pixel = 2.0 * self.distance * (self.fov_y * 0.5).tan() / viewport_height.max(1.0);
        let (right, up, _) = self.basis_f64();
        self.target += (up * dy - right * dx) * per_pixel;
    }

    /// Dollies toward / away from the target; positive `scroll` zooms in.
    pub fn zoom(&mut self, scroll: f64) {
        self.distance = (self.distance * (-scroll * ZOOM_SPEED).exp())
            .clamp(DISTANCE_RANGE.0, DISTANCE_RANGE.1);
    }

    /// Camera position in world space.
    pub fn eye(&self) -> DVec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        self.target + DVec3::new(cp * sy, sp, cp * cy) * self.distance
    }

    /// Near plane distance; the projection has an infinite far plane so this can be tiny.
    pub fn near(&self) -> f64 {
        (self.distance * 0.01).max(1e-6)
    }

    /// `(right, up, forward)` unit vectors of the view in `f64` (picking and gizmos use these).
    pub fn basis_f64(&self) -> (DVec3, DVec3, DVec3) {
        let forward = (self.target - self.eye()).normalize();
        let right = forward.cross(DVec3::Y).normalize();
        (right, right.cross(forward), forward)
    }

    /// `(right, up, forward)` unit vectors of the view, in world axes.
    pub fn basis(&self) -> (Vec3, Vec3, Vec3) {
        let (r, u, f) = self.basis_f64();
        (r.as_vec3(), u.as_vec3(), f.as_vec3())
    }

    /// World position expressed relative to the eye, safe to convert to `f32`.
    pub fn to_camera_relative(&self, world: DVec3) -> Vec3 {
        (world - self.eye()).as_vec3()
    }

    /// Projection * rotation-only view: transforms camera-relative positions to clip space.
    /// Uses an infinite far plane with **reversed Z** (near = 1, far = 0).
    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        let (_, up, forward) = self.basis();
        let view = rh::view::look_to_mat4(Vec3::ZERO, forward, up);
        // WebGPU convention: NDC z in [0, 1], Y up.
        let proj = rh::proj::directx::perspective_infinite_reverse(
            self.fov_y as f32,
            aspect.max(1e-3),
            self.near() as f32,
        );
        proj * view
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec4;

    #[test]
    fn eye_is_at_orbit_distance() {
        let cam = Camera {
            target: DVec3::new(10.0, -3.0, 4.0),
            ..Camera::default()
        };
        assert!(((cam.eye() - cam.target).length() - cam.distance).abs() < 1e-12);
    }

    #[test]
    fn a_framed_box_fits_the_view_in_a_wide_and_a_tall_window() {
        let corners = |lo: DVec3, hi: DVec3| {
            (0..8).map(move |i| {
                DVec3::new(
                    if i & 1 == 0 { lo.x } else { hi.x },
                    if i & 2 == 0 { lo.y } else { hi.y },
                    if i & 4 == 0 { lo.z } else { hi.z },
                )
            })
        };
        let (lo, hi) = (DVec3::new(90.0, -2.0, -30.0), DVec3::new(130.0, 6.0, 10.0));
        for aspect in [2.5_f32, 0.4] {
            let mut cam = Camera::default();
            let (yaw, pitch) = (cam.yaw, cam.pitch);
            cam.frame_bounds((lo, hi), f64::from(aspect));
            assert_eq!((cam.yaw, cam.pitch), (yaw, pitch), "direction kept");
            assert!((cam.target - (lo + hi) * 0.5).length() < 1e-9);
            let view_proj = cam.view_proj(aspect);
            for corner in corners(lo, hi) {
                let clip = view_proj * Vec4::from((cam.to_camera_relative(corner), 1.0));
                let ndc = clip / clip.w;
                assert!(
                    clip.w > 0.0 && ndc.x.abs() <= 1.0 && ndc.y.abs() <= 1.0,
                    "aspect {aspect}: {corner} -> {ndc}"
                );
            }
        }
    }

    #[test]
    fn framing_a_point_or_a_broken_box_stays_sane() {
        let mut cam = Camera::default();
        cam.frame_bounds((DVec3::ONE, DVec3::ONE), 1.0);
        assert_eq!(cam.target, DVec3::ONE);
        assert!(cam.distance >= DISTANCE_RANGE.0 && cam.distance.is_finite());
        let before = cam;
        cam.frame_bounds((DVec3::NAN, DVec3::ONE), 1.0);
        assert_eq!(cam, before);
    }

    #[test]
    fn pitch_is_clamped_at_the_poles() {
        let mut cam = Camera::default();
        cam.orbit(0.0, 1e6);
        assert!(cam.pitch < std::f64::consts::FRAC_PI_2);
        cam.orbit(0.0, -1e7);
        assert!(cam.pitch > -std::f64::consts::FRAC_PI_2);
        let (r, u, f) = cam.basis();
        assert!(r.is_finite() && u.is_finite() && f.is_finite());
    }

    #[test]
    fn look_from_puts_the_eye_where_asked_and_looks_along_forward() {
        let mut cam = Camera::default();
        let eye = DVec3::new(4.0, 2.0, -6.0);
        let forward = DVec3::new(-1.0, -0.3, 2.0).normalize();
        cam.look_from(eye, forward * 3.0, None);
        assert!((cam.eye() - eye).length() < 1e-9);
        assert!((cam.basis_f64().2 - forward).length() < 1e-9);
        assert_eq!(cam.distance, Camera::default().distance, "distance kept");
    }

    #[test]
    fn look_from_centres_the_depth_of_the_point_in_front() {
        let mut cam = Camera::default();
        let eye = DVec3::new(0.0, 0.0, 10.0);
        cam.look_from(eye, DVec3::NEG_Z, Some(DVec3::new(3.0, 1.0, 2.0)));
        assert!((cam.distance - 8.0).abs() < 1e-9);
        assert!((cam.eye() - eye).length() < 1e-9);
        // A point behind the camera is no use: the old distance stays.
        let mut cam = Camera::default();
        cam.look_from(eye, DVec3::NEG_Z, Some(DVec3::new(0.0, 0.0, 20.0)));
        assert_eq!(cam.distance, Camera::default().distance);
    }

    #[test]
    fn look_from_straight_down_stays_finite_and_ignores_garbage() {
        let mut cam = Camera::default();
        cam.look_from(DVec3::new(0.0, 5.0, 0.0), DVec3::NEG_Y, None);
        assert!(cam.pitch < std::f64::consts::FRAC_PI_2);
        assert!((cam.eye() - DVec3::new(0.0, 5.0, 0.0)).length() < 1e-9);
        let before = cam;
        cam.look_from(DVec3::splat(f64::NAN), DVec3::Z, None);
        cam.look_from(DVec3::ZERO, DVec3::ZERO, None);
        assert_eq!(cam, before);
    }

    #[test]
    fn zoom_is_clamped_and_directional() {
        let mut cam = Camera::default();
        let d0 = cam.distance;
        cam.zoom(100.0);
        assert!(cam.distance < d0);
        cam.zoom(-1e9);
        assert_eq!(cam.distance, DISTANCE_RANGE.1);
        cam.zoom(1e9);
        assert_eq!(cam.distance, DISTANCE_RANGE.0);
    }

    #[test]
    fn pan_moves_target_in_view_plane() {
        let mut cam = Camera::default();
        let (right, up, forward) = cam.basis_f64();
        let before = cam.target;
        cam.pan(30.0, -20.0, 800.0);
        let delta = cam.target - before;
        assert!(delta.dot(forward).abs() < 1e-9, "pan must not dolly");
        assert!(
            delta.dot(right) < 0.0,
            "dragging right moves the scene right"
        );
        assert!(delta.dot(up) < 0.0, "dragging down moves the scene down");
    }

    #[test]
    fn target_projects_to_screen_center_with_reversed_z() {
        let cam = Camera::default();
        let clip = cam.view_proj(1.5) * Vec4::from((cam.to_camera_relative(cam.target), 1.0));
        let ndc = clip / clip.w;
        assert!(ndc.x.abs() < 1e-5 && ndc.y.abs() < 1e-5);
        // Reversed Z: nearer = larger depth, always in (0, 1].
        assert!(ndc.z > 0.0 && ndc.z <= 1.0);
        let nearer =
            cam.view_proj(1.5) * Vec4::from((cam.to_camera_relative(cam.target) * 0.5, 1.0));
        assert!(nearer.z / nearer.w > ndc.z);
    }

    #[test]
    fn far_from_origin_camera_relative_values_stay_precise() {
        // 1e9 units from the origin an f32 world position would be off by ~64 units.
        let cam = Camera {
            target: DVec3::new(1.0e9, 0.0, 1.0e9),
            distance: 5.0,
            ..Camera::default()
        };
        let rel = cam.to_camera_relative(cam.target + DVec3::new(0.25, 0.0, 0.0));
        let at_target = cam.to_camera_relative(cam.target);
        assert!((rel.x - at_target.x - 0.25).abs() < 1e-5);
        assert!((at_target.length() - 5.0).abs() < 1e-5);
    }
}
