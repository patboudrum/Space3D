//! The material sample scene (a lit sphere) the preset thumbnails are rendered from; see
//! `scripts/gen-material-thumbs.sh`. Dev hook `SPACE3D_DEV_MATERIAL=<preset id>`.

use space3d_core::material_sample;

use super::Shell;
use crate::viewport::ViewPose;

impl Shell {
    /// Replaces the scene with the sample of the preset `id` (one undo step) and frames it;
    /// `false` if there is no such preset.
    pub fn apply_material_sample(&mut self, id: &str) -> bool {
        let replace = self.scene.children(None).to_vec();
        let built = material_sample(&mut self.scene, id, &replace);
        let result = built.and_then(|sample| {
            let (sphere, view) = (sample.sphere, sample.view);
            self.history.execute(&mut self.scene, sample.command)?;
            self.selection = Some(sphere);
            self.camera_pose = Some(ViewPose {
                eye: view.eye,
                forward: view.forward,
                look_at: Some(view.look_at),
            });
            Ok(())
        });
        let built = result.is_ok();
        if built {
            self.faces.clear();
            self.elements.clear();
            self.clear_previews();
            self.world_preview = None;
            self.post_preview = None;
            self.files.mark_dirty();
        }
        self.finish_edit(result);
        built
    }
}
