//! What the 3D viewport gets from the shell: the objects, lights, lens, world and materials, each
//! with the live (not yet recorded) edits applied.

use space3d_core::{
    AoParams, FogParams, ImageId, LensParams, Material, MaterialId, PostParams, SceneImage,
    ShadowParams, WorldParams,
};

use super::Shell;
use crate::scene_objects::{self, SceneCity, SceneField, SceneLight, SceneObject, SceneVolume};

impl Shell {
    /// Mesh nodes to draw in the 3D viewport (with the live gizmo preview applied).
    pub fn scene_objects(&self) -> Vec<SceneObject> {
        // With a modeling symmetry the mirror images of the selected faces are lit too, in
        // another tint.
        // Easy mode is for looking: nothing is outlined (the selection is kept for Advanced).
        let selection = self.selection.filter(|_| !self.is_easy());
        let images = super::mirror_selection::mirror_images(
            &self.scene,
            selection,
            &self.faces,
            self.viewport.model_symmetry(),
        );
        let mut objects = scene_objects::collect_live(
            &self.scene,
            selection,
            (&self.faces, &images),
            self.preview,
            (&self.face_preview, &self.modifier_preview),
            &self.live_stacks,
        );
        if let Some((node, planet)) = self.planet_preview {
            objects
                .iter_mut()
                .filter(|o| o.node == node)
                .for_each(|o| o.planet = Some(planet));
        }
        if let Some((node, star)) = self.star_preview {
            objects
                .iter_mut()
                .filter(|o| o.node == node)
                .for_each(|o| o.star = Some(star));
        }
        self.show_boolean_preview(&mut objects);
        objects
    }

    /// The lights of the scene (with the live edits applied): the light nodes, then the stars.
    /// The renderer keeps only its first few.
    pub fn scene_lights(&self) -> Vec<SceneLight> {
        scene_objects::collect_lights(
            &self.scene,
            self.preview,
            self.light_preview,
            self.star_preview,
        )
    }

    /// Every volume of haze, with the live gizmo and settings edits applied.
    pub fn scene_volumes(&self) -> Vec<SceneVolume> {
        scene_objects::collect_volumes(&self.scene, self.preview, self.volume_preview)
    }

    /// The camera's lens as the viewport must use it, with the live edit applied.
    pub fn lens(&self) -> LensParams {
        self.lens_preview.unwrap_or(*self.scene.lens())
    }

    /// The fog as the viewport must draw it, with the live edit applied.
    pub fn fog(&self) -> FogParams {
        self.fog_preview.unwrap_or(*self.scene.fog())
    }

    /// The shadows as the viewport must draw them, with the live edit applied.
    pub fn shadows(&self) -> ShadowParams {
        self.shadow_preview.unwrap_or(*self.scene.shadows())
    }

    /// The ambient occlusion as the viewport must draw it, with the live edit applied.
    pub fn ao(&self) -> AoParams {
        self.ao_preview.unwrap_or(*self.scene.ao())
    }

    /// The post-processing as the viewport must draw it, with the live edit applied.
    pub fn post(&self) -> PostParams {
        self.post_preview.unwrap_or(*self.scene.post())
    }

    /// City nodes whose buildings the viewport draws by instancing.
    pub fn scene_cities(&self) -> Vec<SceneCity> {
        scene_objects::collect_cities(&self.scene, self.preview)
    }

    /// The asteroid field nodes the viewport draws by instancing.
    pub fn scene_fields(&self) -> Vec<SceneField> {
        scene_objects::collect_fields(&self.scene, self.preview)
    }

    /// The world (starfield, nebula, light) as the viewport must draw it, with the live edit applied.
    pub fn world(&self) -> WorldParams {
        self.world_preview.unwrap_or(*self.scene.world())
    }

    /// The image library, by id, for the viewport (pixels are shared, not copied).
    pub fn images(&self) -> Vec<(ImageId, SceneImage)> {
        self.scene.images().map(|(id, i)| (id, i.clone())).collect()
    }

    /// The material library as the viewport must draw it (with the live edit applied), by id.
    pub fn materials(&self) -> Vec<(MaterialId, Material)> {
        self.scene
            .materials()
            .map(|(id, material)| match &self.material_preview {
                Some((previewed, live)) if *previewed == id => (id, live.clone()),
                _ => (id, material.clone()),
            })
            .collect()
    }
}
