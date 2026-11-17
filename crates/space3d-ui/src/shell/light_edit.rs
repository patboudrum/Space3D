//! Applying the light, volume, lens, fog, shadow and ambient occlusion requests of the editor.

use glam::DVec3;
use space3d_core::{
    AddNode, LightKind, LightParams, NodeKind, SceneError, SetAo, SetFog, SetLens, SetLight,
    SetPost, SetShadows, SetVolume, Transform, VolumeParams,
};

use super::Shell;
use crate::outliner::EditRequest;
use crate::strings;

impl Shell {
    /// Applies a light, lens or fog request. `None` for a live preview (nothing recorded, nothing to
    /// report), otherwise the result of the undo-able command.
    pub(super) fn apply_light(&mut self, request: EditRequest) -> Option<Result<(), SceneError>> {
        let scene = &mut self.scene;
        Some(match request {
            EditRequest::AddLight { kind, parent } => {
                let id = scene.allocate_id();
                let command = AddNode::new(id, strings::light_kind_name(kind), NodeKind::Group)
                    .under(parent)
                    .with_light(LightParams::new(kind))
                    .with_transform(light_transform(kind, parent.is_none()));
                let result = self.history.execute(scene, command);
                if result.is_ok() {
                    self.selection = Some(id);
                    self.faces.clear();
                }
                result
            }
            EditRequest::AddVolume { shape, parent } => {
                let id = scene.allocate_id();
                let command = AddNode::new(id, strings::volume_shape_name(shape), NodeKind::Group)
                    .under(parent)
                    .with_volume(VolumeParams {
                        shape,
                        ..VolumeParams::default()
                    })
                    .with_transform(volume_transform(parent.is_none()));
                let result = self.history.execute(scene, command);
                if result.is_ok() {
                    self.selection = Some(id);
                    self.faces.clear();
                }
                result
            }
            EditRequest::PreviewVolume(node, volume) => {
                self.volume_preview = Some((node, volume));
                return None;
            }
            EditRequest::SetVolume(node, volume) => {
                self.volume_preview = None;
                self.history.execute(scene, SetVolume::new(node, volume))
            }
            EditRequest::PreviewLight(node, light) => {
                self.light_preview = Some((node, light));
                return None;
            }
            EditRequest::SetLight(node, light) => {
                self.light_preview = None;
                self.history.execute(scene, SetLight::new(node, light))
            }
            EditRequest::PreviewLens(lens) => {
                self.lens_preview = Some(lens);
                return None;
            }
            EditRequest::SetLens(lens) => {
                self.lens_preview = None;
                self.history.execute(scene, SetLens::new(lens))
            }
            EditRequest::PreviewFog(fog) => {
                self.fog_preview = Some(fog);
                return None;
            }
            EditRequest::SetFog(fog) => {
                self.fog_preview = None;
                self.history.execute(scene, SetFog::new(fog))
            }
            EditRequest::PreviewShadows(shadows) => {
                self.shadow_preview = Some(shadows);
                return None;
            }
            EditRequest::SetShadows(shadows) => {
                self.shadow_preview = None;
                self.history.execute(scene, SetShadows::new(shadows))
            }
            EditRequest::PreviewAo(ao) => {
                self.ao_preview = Some(ao);
                return None;
            }
            EditRequest::SetAo(ao) => {
                self.ao_preview = None;
                self.history.execute(scene, SetAo::new(ao))
            }
            EditRequest::PreviewPost(post) => {
                self.post_preview = Some(post);
                return None;
            }
            EditRequest::SetPost(post) => {
                self.post_preview = None;
                self.history.execute(scene, SetPost::new(post))
            }
            _ => return None,
        })
    }
}

/// Where a new light starts: a few units above the ground at the top level, and aimed down
/// (a sun slanted, like a late afternoon), since a light shines along its local `-Z`.
fn light_transform(kind: LightKind, at_top_level: bool) -> Transform {
    if !at_top_level {
        return Transform::IDENTITY;
    }
    let (height, pitch) = match kind {
        LightKind::Sun => (6.0, -0.9),
        LightKind::Point => (3.0, 0.0),
        LightKind::Area => (4.0, -std::f64::consts::FRAC_PI_2),
    };
    Transform {
        translation: DVec3::new(2.0, height, 3.0),
        rotation: glam::DQuat::from_euler(glam::EulerRot::YXZ, 0.5, pitch, 0.0),
        ..Transform::IDENTITY
    }
}

/// Where a new volume starts: a few units above the ground at the top level, 3 units in radius
/// (a unit shape scaled), so that it holds a visible amount of haze.
fn volume_transform(at_top_level: bool) -> Transform {
    if !at_top_level {
        return Transform::IDENTITY;
    }
    Transform {
        translation: DVec3::new(0.0, 3.0, 0.0),
        scale: DVec3::splat(3.0),
        ..Transform::IDENTITY
    }
}
