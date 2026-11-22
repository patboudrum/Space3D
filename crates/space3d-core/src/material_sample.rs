//! A sample scene for one material preset: a sphere, a key light and a neutral sky, the way
//! material pickers show a look. The application renders it to make the preset thumbnails
//! (`scripts/gen-material-thumbs.sh`); it is deterministic, so a thumbnail can be regenerated.

use glam::{DQuat, DVec3};
use space3d_spacekit::{LightKind, LightParams, PostParams, WorldParams};

use crate::batch::Batch;
use crate::commands::{AddNode, RemoveNode};
use crate::easy::EasyView;
use crate::material::MaterialTarget;
use crate::material_commands::AddMaterial;
use crate::material_presets::preset;
use crate::post_command::SetPost;
use crate::primitive::PrimitiveKind;
use crate::scene::{NodeId, NodeKind, Scene, SceneError, Transform};
use crate::world_command::SetWorld;

/// The sample scene, ready to run through a [`History`](crate::History).
#[derive(Debug)]
pub struct MaterialSample {
    /// Removes what it replaces, then adds the sphere, its material, the light and the sky.
    pub command: Batch,
    /// The sphere.
    pub sphere: NodeId,
    /// The camera that frames it.
    pub view: EasyView,
}

/// A soft, nearly colourless sky: metals have something to reflect, and no colour cast hides
/// the preset's own (a nebula would tint every sample).
fn studio_sky() -> WorldParams {
    WorldParams {
        seed: 11,
        star_density: 0.0,
        nebula_amount: 1.0,
        nebula_scale: 0.5,
        nebula_glow: 1.0,
        palette: [[0.85, 0.88, 0.95], [0.45, 0.48, 0.55], [1.0, 0.97, 0.9]],
        light_intensity: 0.9,
        ..WorldParams::default()
    }
}

/// Builds the sample of the preset `preset_id`; `replace` lists the nodes it takes the place of
/// (the starting cube). The scene is not changed until the returned command runs.
pub fn material_sample(
    scene: &mut Scene,
    preset_id: &str,
    replace: &[NodeId],
) -> Result<MaterialSample, SceneError> {
    let preset = preset(preset_id)
        .ok_or_else(|| SceneError::InvalidMaterial(format!("unknown preset {preset_id}")))?;
    let sphere = scene.allocate_id();
    let mut batch = Batch::new("scene.material_sample");
    for &id in replace {
        batch.push(RemoveNode::new(id));
    }
    batch.push(AddNode::new(
        sphere,
        preset_id,
        NodeKind::Mesh(PrimitiveKind::Sphere),
    ));
    batch.push(
        AddMaterial::new(scene.allocate_material_id(), preset.material(preset_id))
            .assigned_to(MaterialTarget::object(sphere)),
    );
    // Key light from the upper left and the front: the lit side faces the camera.
    let key_from = DVec3::new(-0.7, 0.8, 0.9).normalize();
    let mut sun = LightParams::new(LightKind::Sun);
    sun.color = [1.0, 0.97, 0.92];
    sun.intensity = 1.6;
    batch.push(
        AddNode::new(scene.allocate_id(), "key", NodeKind::Group)
            .with_light(sun)
            .with_transform(Transform {
                translation: key_from * 6.0,
                rotation: DQuat::from_rotation_arc(DVec3::NEG_Z, -key_from),
                scale: DVec3::ONE,
            }),
    );
    // Two soft boxes: a broad one on the left that the metals mirror, and a cool rim light from
    // behind on the right.
    for (name, from, colour, intensity) in [
        ("fill", DVec3::new(-4.0, 1.0, 3.0), [1.0, 0.98, 0.95], 55.0),
        ("rim", DVec3::new(4.0, 1.5, -3.0), [0.75, 0.85, 1.0], 35.0),
    ] {
        let mut panel = LightParams::new(LightKind::Area);
        panel.color = colour;
        panel.intensity = intensity;
        panel.size = 3.0;
        panel.height = 3.0;
        batch.push(
            AddNode::new(scene.allocate_id(), name, NodeKind::Group)
                .with_light(panel)
                .with_transform(Transform {
                    translation: from,
                    rotation: DQuat::from_rotation_arc(DVec3::NEG_Z, -from.normalize()),
                    scale: DVec3::ONE,
                }),
        );
    }
    batch.push(SetWorld::new(studio_sky()));
    batch.push(SetPost::new(PostParams {
        bloom: true,
        bloom_intensity: 0.5,
        ..PostParams::default()
    }));
    let eye = DVec3::new(0.0, 0.0, 3.4);
    Ok(MaterialSample {
        command: batch,
        sphere,
        view: EasyView {
            eye,
            forward: DVec3::NEG_Z,
            look_at: DVec3::ZERO,
        },
    })
}
