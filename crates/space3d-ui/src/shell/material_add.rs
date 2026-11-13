//! Creating a material from the "+ New" button or from a library preset.

use space3d_core::{
    AddMaterial, History, Material, MaterialTarget, Scene, SceneError, preset as library_preset,
};

use crate::strings;

/// Creates a material (plain, or from the library preset `preset`) and assigns it to `target` if
/// there is one, in one undo step.
pub(super) fn add_material(
    scene: &mut Scene,
    history: &mut History,
    preset: Option<&str>,
    target: Option<MaterialTarget>,
) -> Result<(), SceneError> {
    let material = match preset {
        None => Material::new(strings::new_name(scene.material_count() + 1)),
        Some(id) => library_preset(id)
            .ok_or_else(|| SceneError::InvalidMaterial(format!("unknown preset {id}")))?
            .material(strings::preset_name(id)),
    };
    let mut command = AddMaterial::new(scene.allocate_material_id(), material);
    if let Some(target) = target {
        command = command.assigned_to(target);
    }
    history.execute(scene, command)
}
