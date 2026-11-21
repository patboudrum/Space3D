//! The camera as the UI needs it: projecting world points to the viewport rectangle and turning
//! a pointer position into a world-space ray. Mirrors the renderer's camera (all `f64`).

use egui::{Pos2, Rect, pos2};
use glam::DVec3;
use space3d_core::Ray;

/// Camera frame of the 3D viewport, filled by the app from the renderer's camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportView {
    /// Eye position in world space.
    pub eye: DVec3,
    /// Unit vector pointing right on screen.
    pub right: DVec3,
    /// Unit vector pointing up on screen.
    pub up: DVec3,
    /// Unit vector pointing into the scene.
    pub forward: DVec3,
    /// Tangent of half the vertical field of view.
    pub tan_half_fov: f64,
}

impl ViewportView {
    fn aspect(rect: Rect) -> f64 {
        f64::from(rect.width()) / f64::from(rect.height().max(1.0))
    }

    /// This point of view as a glTF camera (the field of view is the vertical one).
    pub fn export_camera(&self) -> space3d_io::ExportCamera {
        space3d_io::ExportCamera::new(
            self.eye,
            self.forward,
            self.up,
            2.0 * self.tan_half_fov.atan(),
        )
    }

    /// Screen position of a world point inside `rect`, `None` when it is behind the camera.
    pub fn project(&self, point: DVec3, rect: Rect) -> Option<Pos2> {
        let rel = point - self.eye;
        let depth = rel.dot(self.forward);
        if depth < 1e-9 {
            return None;
        }
        let half_h = depth * self.tan_half_fov;
        let ndc_x = rel.dot(self.right) / (half_h * Self::aspect(rect));
        let ndc_y = rel.dot(self.up) / half_h;
        let centre = rect.center();
        Some(pos2(
            centre.x + ndc_x as f32 * rect.width() * 0.5,
            centre.y - ndc_y as f32 * rect.height() * 0.5,
        ))
    }

    /// World-space ray (unit direction) through a screen position of `rect`.
    pub fn ray(&self, pos: Pos2, rect: Rect) -> Ray {
        let centre = rect.center();
        let ndc_x = f64::from((pos.x - centre.x) / (rect.width() * 0.5).max(1.0));
        let ndc_y = f64::from(-(pos.y - centre.y) / (rect.height() * 0.5).max(1.0));
        let dir = self.forward
            + self.right * (ndc_x * self.tan_half_fov * Self::aspect(rect))
            + self.up * (ndc_y * self.tan_half_fov);
        Ray {
            origin: self.eye,
            dir: dir.normalize(),
        }
    }

    /// World length that spans `points` screen points at the depth of `at`.
    pub fn world_size_of(&self, at: DVec3, rect: Rect, points: f32) -> f64 {
        let depth = (at - self.eye).dot(self.forward).max(1e-9);
        2.0 * depth * self.tan_half_fov * f64::from(points) / f64::from(rect.height().max(1.0))
    }
}

#[cfg(test)]
pub(super) fn test_view() -> ViewportView {
    // Looks down -Z from (0, 0, 10), 45 degrees vertical field of view.
    ViewportView {
        eye: DVec3::new(0.0, 0.0, 10.0),
        right: DVec3::X,
        up: DVec3::Y,
        forward: DVec3::NEG_Z,
        tan_half_fov: (22.5f64).to_radians().tan(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect() -> Rect {
        Rect::from_min_size(pos2(100.0, 50.0), egui::vec2(400.0, 300.0))
    }

    #[test]
    fn centre_of_the_view_projects_to_the_centre_of_the_rect() {
        let p = test_view().project(DVec3::ZERO, rect()).unwrap();
        assert!((p - rect().center()).length() < 1e-4);
    }

    #[test]
    fn up_and_right_map_to_screen_directions() {
        let view = test_view();
        let p = view.project(DVec3::new(1.0, 1.0, 0.0), rect()).unwrap();
        assert!(p.x > rect().center().x, "right of centre");
        assert!(
            p.y < rect().center().y,
            "above centre (screen y grows down)"
        );
    }

    #[test]
    fn points_behind_the_camera_are_not_projected() {
        assert!(
            test_view()
                .project(DVec3::new(0.0, 0.0, 20.0), rect())
                .is_none()
        );
    }

    #[test]
    fn ray_through_a_projected_point_passes_through_it() {
        let view = test_view();
        let rect = rect();
        for point in [
            DVec3::new(1.5, -0.7, 0.0),
            DVec3::new(-3.0, 2.0, -5.0),
            DVec3::new(0.2, 0.2, 8.0),
        ] {
            let screen = view.project(point, rect).unwrap();
            let ray = view.ray(screen, rect);
            let to_point = point - ray.origin;
            let off_ray = to_point - ray.dir * to_point.dot(ray.dir);
            assert!(off_ray.length() < 1e-4, "{point:?}: {}", off_ray.length());
        }
    }

    #[test]
    fn world_size_matches_the_projection() {
        let view = test_view();
        let rect = rect();
        let size = view.world_size_of(DVec3::ZERO, rect, 100.0);
        let a = view.project(DVec3::ZERO, rect).unwrap();
        let b = view.project(DVec3::new(size, 0.0, 0.0), rect).unwrap();
        assert!(((b - a).length() - 100.0).abs() < 0.01);
    }
}
