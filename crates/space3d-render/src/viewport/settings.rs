//! The scene-wide settings of the renderer: materials, world, lights, lens, fog, shadows,
//! ambient occlusion and post-processing. Each setter keeps the previous value when given an invalid one, so a bad
//! value can never blank the view.

use space3d_spacekit::{AoParams, FogParams, LensParams, PostParams, ShadowParams, WorldParams};

use super::ViewportRenderer;
use crate::base_maps::ImageData;
use crate::lights::DrawLight;
use crate::material::MaterialParams;
use crate::volumes::DrawVolume;

impl ViewportRenderer {
    /// Sets the materials objects can refer to: [`DrawObject::material`] `i` (from 1) is
    /// `materials[i - 1]`; 0 and any index past the end are the built-in default material.
    pub fn set_materials(&mut self, materials: &[MaterialParams]) {
        self.materials = materials.to_vec();
    }

    /// Sets the pictures that [`MaterialParams::base_map`] `Some(i)` refers to (`images[i]`). The
    /// texture array is rebuilt only when a picture is added, removed or replaced (a different
    /// allocation), so calling this every frame with the same pictures costs a pointer compare.
    pub fn set_images(&mut self, images: &[ImageData]) {
        self.images = images.to_vec();
    }

    /// Sets the world: the starfield and nebula drawn behind the scene, which also set the
    /// ambient and key light of every object. Invalid parameters are ignored (the previous
    /// world stays), so a bad value can never blank the view.
    pub fn set_world(&mut self, world: &WorldParams) {
        match world.validate() {
            Ok(()) => self.world = *world,
            Err(err) => tracing::warn!("world ignored: {err}"),
        }
    }

    /// Sets the scene's lights, added to the sky's key light. Invalid ones are dropped, and only
    /// the first [`space3d_spacekit::MAX_LIGHTS`] shade.
    pub fn set_lights(&mut self, lights: &[DrawLight]) {
        self.lights = crate::lights::valid(lights);
    }

    /// Sets the camera's lens: with depth of field on, what is out of focus is blurred. An invalid
    /// lens is ignored. The caller sets [`Camera::fov_y`] itself (see [`LensParams::fov_y`]).
    pub fn set_lens(&mut self, lens: &LensParams) {
        match lens.validate() {
            Ok(()) => self.lens = *lens,
            Err(err) => tracing::warn!("lens ignored: {err}"),
        }
    }

    /// Sets the fog blended over the scene (off by default). An invalid fog is ignored.
    pub fn set_fog(&mut self, fog: &FogParams) {
        match fog.validate() {
            Ok(()) => self.fog = *fog,
            Err(err) => tracing::warn!("fog ignored: {err}"),
        }
    }

    /// Sets the volumes of haze drawn over the scene after the fog (none by default). Invalid
    /// ones are dropped, and only the first [`crate::MAX_DRAWN_VOLUMES`] are drawn.
    pub fn set_volumes(&mut self, volumes: &[DrawVolume]) {
        self.volumes = volumes.to_vec();
    }

    /// Sets the shadows of the key light (off by default). Invalid ones are ignored.
    pub fn set_shadows(&mut self, shadows: &ShadowParams) {
        match shadows.validate() {
            Ok(()) => self.shadows = *shadows,
            Err(err) => tracing::warn!("shadows ignored: {err}"),
        }
    }

    /// Sets the ambient occlusion that darkens creases and contacts (off by default). Invalid
    /// parameters are ignored.
    pub fn set_ao(&mut self, ao: &AoParams) {
        match ao.validate() {
            Ok(()) => self.ao = *ao,
            Err(err) => tracing::warn!("ambient occlusion ignored: {err}"),
        }
    }

    /// Sets the post-processing: bloom and temporal anti-aliasing (both off by default). Invalid
    /// parameters are ignored.
    pub fn set_post(&mut self, post: &PostParams) {
        match post.validate() {
            Ok(()) => self.post = *post,
            Err(err) => tracing::warn!("post-processing ignored: {err}"),
        }
    }
}
