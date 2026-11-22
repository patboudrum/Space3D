//! A point of view the UI asked for while a city or an asteroid field was still being built.
//!
//! Such an object is built off the UI thread, and when it lands the viewport looks at it from
//! outside. A scene template that carries its own camera would lose it to that. The pose is
//! therefore held until the object has landed, then given back once more; any camera gesture,
//! a framing request, or nothing left to build drops it.

use space3d_ui::ViewPose;

/// What [`PoseHold`] was told since the last frame.
#[derive(Debug, Default)]
pub struct PoseHold {
    pose: Option<ViewPose>,
}

impl PoseHold {
    /// The UI set the camera to `pose`.
    pub fn set(&mut self, pose: ViewPose) {
        self.pose = Some(pose);
    }

    /// The camera was framed on a box or moved by the user: the held pose is stale.
    pub fn drop_pose(&mut self) {
        self.pose = None;
    }

    /// The pose a freshly built object must not override, if one is held.
    pub fn pose(&self) -> Option<ViewPose> {
        self.pose
    }

    /// End of a frame: with nothing left to build, there is nothing to hold the pose for.
    pub fn end_frame(&mut self, building: bool) {
        if !building {
            self.pose = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::*;

    fn pose(x: f64) -> ViewPose {
        ViewPose {
            eye: DVec3::new(x, 1.0, 2.0),
            forward: DVec3::NEG_Z,
            look_at: None,
        }
    }

    #[test]
    fn a_pose_is_held_while_something_is_being_built() {
        let mut hold = PoseHold::default();
        assert_eq!(hold.pose(), None);
        hold.set(pose(1.0));
        hold.end_frame(true);
        assert_eq!(hold.pose(), Some(pose(1.0)));
        // Still held for the frame the object lands in, then let go.
        hold.end_frame(true);
        assert_eq!(hold.pose(), Some(pose(1.0)));
        hold.end_frame(false);
        assert_eq!(hold.pose(), None);
    }

    #[test]
    fn nothing_to_build_means_nothing_held() {
        let mut hold = PoseHold::default();
        hold.set(pose(1.0));
        hold.end_frame(false);
        assert_eq!(hold.pose(), None);
    }

    #[test]
    fn a_gesture_or_a_framing_drops_the_pose() {
        let mut hold = PoseHold::default();
        hold.set(pose(1.0));
        hold.drop_pose();
        assert_eq!(hold.pose(), None);
        hold.end_frame(true);
        assert_eq!(hold.pose(), None, "it does not come back by itself");
    }

    #[test]
    fn the_latest_pose_wins() {
        let mut hold = PoseHold::default();
        hold.set(pose(1.0));
        hold.set(pose(2.0));
        assert_eq!(hold.pose(), Some(pose(2.0)));
    }
}
