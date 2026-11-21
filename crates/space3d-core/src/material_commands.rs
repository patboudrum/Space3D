//! The material library of a scene and the undo-able commands that edit it.
//!
//! Every command is atomic: it either applies completely or leaves the scene untouched. Material
//! ids are never reused, so a command that refers to one stays valid across undo / redo.

use crate::boolean_error::SelectionError;
use crate::command::Command;
use crate::material::{MAX_MATERIALS, Material, MaterialId, MaterialTarget, invalid};
use crate::scene::{Scene, SceneError};

impl Scene {
    /// The material with this id.
    pub fn material(&self, id: MaterialId) -> Option<&Material> {
        self.materials.get(&id)
    }

    /// The whole library, ordered by id.
    pub fn materials(&self) -> impl Iterator<Item = (MaterialId, &Material)> {
        self.materials.iter().map(|(&id, m)| (id, m))
    }

    /// Number of materials in the library.
    pub fn material_count(&self) -> usize {
        self.materials.len()
    }

    /// Reserves a fresh material id (never reused, so calling this without using it is harmless).
    pub fn allocate_material_id(&mut self) -> MaterialId {
        let id = MaterialId::from_raw(self.next_material);
        self.next_material += 1;
        id
    }

    /// Makes sure future ids are at least `next` (restoring the counter of a saved scene).
    pub(crate) fn raise_next_material(&mut self, next: u32) {
        self.next_material = self.next_material.max(next);
    }

    /// Everything that uses material `id`, in hierarchy order (object first, then its faces).
    pub fn material_uses(&self, id: MaterialId) -> Vec<MaterialTarget> {
        let mut uses = Vec::new();
        for (node_id, _) in self.walk() {
            let Some(node) = self.node(node_id) else {
                continue;
            };
            if node.material == Some(id) {
                uses.push(MaterialTarget::object(node_id));
            }
            uses.extend(
                node.face_materials
                    .iter()
                    .filter(|&(_, &m)| m == id)
                    .map(|(&face, _)| MaterialTarget::face(node_id, face)),
            );
        }
        uses
    }

    /// The material stored exactly in the slot `target` names (no fallback to the object's).
    pub fn material_in_slot(&self, target: MaterialTarget) -> Option<MaterialId> {
        let node = self.node(target.node)?;
        match target.face {
            None => node.material,
            Some(face) => node.face_materials.get(&face).copied(),
        }
    }

    /// Checks that the base map of `material` is in the image library.
    fn check_base_map(&self, material: &Material) -> Result<(), SceneError> {
        match material.base_map {
            Some(id) if !self.images.contains_key(&id) => Err(SceneError::ImageNotFound(id.raw())),
            _ => Ok(()),
        }
    }

    /// Checks that `target` names an existing mesh node (and face).
    fn check_target(&self, target: MaterialTarget) -> Result<(), SceneError> {
        let node = self
            .node(target.node)
            .ok_or(SceneError::NotFound(target.node))?;
        let mesh = node.base_mesh().ok_or(SceneError::NotAMesh(target.node))?;
        match target.face {
            Some(face) if face as usize >= mesh.face_count() => {
                Err(SceneError::Selection(SelectionError::FaceMissing))
            }
            _ => Ok(()),
        }
    }

    /// Writes `material` into a slot without validating it; returns what was there.
    fn write_slot(
        &mut self,
        target: MaterialTarget,
        material: Option<MaterialId>,
    ) -> Result<Option<MaterialId>, SceneError> {
        let node = self.node_mut(target.node)?;
        Ok(match (target.face, material) {
            (None, material) => std::mem::replace(&mut node.material, material),
            (Some(face), Some(id)) => node.face_materials.insert(face, id),
            (Some(face), None) => node.face_materials.remove(&face),
        })
    }
}

/// Adds a material to the library, optionally assigning it at once to one or several slots (one
/// undo step).
#[derive(Debug, Clone)]
pub struct AddMaterial {
    id: MaterialId,
    material: Material,
    assign: Vec<MaterialTarget>,
    /// What each slot of `assign` held before, in the same order.
    previous: Vec<Option<MaterialId>>,
}

impl AddMaterial {
    /// Adds `material` under `id` (reserved beforehand with [`Scene::allocate_material_id`]).
    pub fn new(id: MaterialId, material: Material) -> Self {
        Self {
            id,
            material,
            assign: Vec::new(),
            previous: Vec::new(),
        }
    }

    /// Also assigns the new material to `target`.
    pub fn assigned_to(mut self, target: MaterialTarget) -> Self {
        self.assign.push(target);
        self
    }

    /// Also assigns the new material to every slot of `targets` (all or nothing).
    pub fn assigned_to_all(mut self, targets: impl IntoIterator<Item = MaterialTarget>) -> Self {
        self.assign.extend(targets);
        self
    }
}

impl Command for AddMaterial {
    fn label_key(&self) -> &'static str {
        "scene.add_material"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        self.material.validate().map_err(invalid)?;
        scene.check_base_map(&self.material)?;
        if scene.materials.len() >= MAX_MATERIALS {
            return Err(invalid(format!("at most {MAX_MATERIALS} materials")));
        }
        if scene.materials.contains_key(&self.id) {
            return Err(invalid(format!(
                "material {} already exists",
                self.id.raw()
            )));
        }
        for &target in &self.assign {
            scene.check_target(target)?;
        }
        scene.materials.insert(self.id, self.material.clone());
        scene.raise_next_material(self.id.raw() + 1);
        self.previous = write_slots(scene, &self.assign, Some(self.id))?;
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        restore_slots(scene, &self.assign, std::mem::take(&mut self.previous))?;
        scene
            .materials
            .remove(&self.id)
            .map(drop)
            .ok_or(SceneError::MaterialNotFound(self.id.raw()))
    }
}

/// Replaces the parameters of a material (rename, recolour...). Everything using it follows.
#[derive(Debug, Clone)]
pub struct SetMaterial {
    id: MaterialId,
    new: Material,
    old: Option<Material>,
}

impl SetMaterial {
    /// Makes `material` the new content of material `id`.
    pub fn new(id: MaterialId, material: Material) -> Self {
        Self {
            id,
            new: material,
            old: None,
        }
    }
}

impl Command for SetMaterial {
    fn label_key(&self) -> &'static str {
        "scene.set_material"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        self.new.validate().map_err(invalid)?;
        scene.check_base_map(&self.new)?;
        let slot = scene
            .materials
            .get_mut(&self.id)
            .ok_or(SceneError::MaterialNotFound(self.id.raw()))?;
        self.old = Some(std::mem::replace(slot, self.new.clone()));
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let old = self.old.take().ok_or(SceneError::NotApplied)?;
        let slot = scene
            .materials
            .get_mut(&self.id)
            .ok_or(SceneError::MaterialNotFound(self.id.raw()))?;
        *slot = old;
        Ok(())
    }
}

/// Writes `material` into every slot of `targets` (already checked); returns what each held.
fn write_slots(
    scene: &mut Scene,
    targets: &[MaterialTarget],
    material: Option<MaterialId>,
) -> Result<Vec<Option<MaterialId>>, SceneError> {
    targets
        .iter()
        .map(|&target| scene.write_slot(target, material))
        .collect()
}

/// Puts back what [`write_slots`] replaced. Slots are restored last to first so that a slot listed
/// twice ends up with its original content.
fn restore_slots(
    scene: &mut Scene,
    targets: &[MaterialTarget],
    previous: Vec<Option<MaterialId>>,
) -> Result<(), SceneError> {
    for (&target, old) in targets.iter().zip(previous).rev() {
        scene.write_slot(target, old)?;
    }
    Ok(())
}

/// Assigns a material to an object or to faces of its base mesh; `None` clears the slots (a
/// cleared face falls back to the object's material, a cleared object to the default look).
/// Several slots are assigned all or nothing, as one undo step.
#[derive(Debug, Clone)]
pub struct AssignMaterial {
    targets: Vec<MaterialTarget>,
    material: Option<MaterialId>,
    previous: Option<Vec<Option<MaterialId>>>,
}

impl AssignMaterial {
    /// Puts `material` in the slot `target` names.
    pub fn new(target: MaterialTarget, material: Option<MaterialId>) -> Self {
        Self::many(vec![target], material)
    }

    /// Puts `material` in every slot of `targets` (for instance all the selected faces).
    pub fn many(targets: Vec<MaterialTarget>, material: Option<MaterialId>) -> Self {
        Self {
            targets,
            material,
            previous: None,
        }
    }
}

impl Command for AssignMaterial {
    fn label_key(&self) -> &'static str {
        "scene.assign_material"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        for &target in &self.targets {
            scene.check_target(target)?;
        }
        if let Some(id) = self.material
            && !scene.materials.contains_key(&id)
        {
            return Err(SceneError::MaterialNotFound(id.raw()));
        }
        self.previous = Some(write_slots(scene, &self.targets, self.material)?);
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let previous = self.previous.take().ok_or(SceneError::NotApplied)?;
        restore_slots(scene, &self.targets, previous)
    }
}

/// Deletes a material; everything that used it goes back to the default look.
#[derive(Debug, Clone)]
pub struct RemoveMaterial {
    id: MaterialId,
    removed: Option<(Material, Vec<MaterialTarget>)>,
}

impl RemoveMaterial {
    /// Deletes material `id`.
    pub fn new(id: MaterialId) -> Self {
        Self { id, removed: None }
    }
}

impl Command for RemoveMaterial {
    fn label_key(&self) -> &'static str {
        "scene.remove_material"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let uses = scene.material_uses(self.id);
        let material = scene
            .materials
            .remove(&self.id)
            .ok_or(SceneError::MaterialNotFound(self.id.raw()))?;
        for &target in &uses {
            scene.write_slot(target, None)?;
        }
        self.removed = Some((material, uses));
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let (material, uses) = self.removed.take().ok_or(SceneError::NotApplied)?;
        scene.materials.insert(self.id, material);
        for target in uses {
            scene.write_slot(target, Some(self.id))?;
        }
        Ok(())
    }
}
