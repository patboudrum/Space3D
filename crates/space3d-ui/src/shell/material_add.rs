//! Creating a material from the "+ New" button or from a library preset.

use space3d_core::{
    AddMaterial, History, Material, MaterialTarget, Scene, SceneError, preset as library_preset,
};

use crate::strings;

/// Creates a material (plain, or from the library preset `preset`) and assigns it to every slot of
/// `targets`, in one undo step.
pub(super) fn add_material(
    scene: &mut Scene,
    history: &mut History,
    preset: Option<&str>,
    targets: Vec<MaterialTarget>,
) -> Result<(), SceneError> {
    let material = match preset {
        None => Material::new(strings::new_name(scene.material_count() + 1)),
        Some(id) => library_preset(id)
            .ok_or_else(|| SceneError::InvalidMaterial(format!("unknown preset {id}")))?
            .material(strings::preset_name(id)),
    };
    let command = AddMaterial::new(scene.allocate_material_id(), material).assigned_to_all(targets);
    history.execute(scene, command)
}
