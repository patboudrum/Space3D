//! From generator surface labels to materials: a generated ship comes out with glowing windows,
//! coloured navigation lights and an engine glow, in the same undo step as the object itself.
//!
//! Materials are found **by name** in the library (so a re-roll reuses them, and an edit the user
//! made to one — a different glow colour — survives) and created when missing. The hull look goes
//! on the object, every other surface on its faces.

use std::collections::BTreeMap;
use std::sync::Arc;

use space3d_gen::Surface;

use crate::material::{MAX_MATERIALS, Material, MaterialId, invalid};
use crate::scene::{Scene, SceneError};
use crate::shared_mesh::SharedMesh;

/// A generated mesh with the [`Surface`] of each face and the names to give new materials.
#[derive(Debug, Clone)]
pub struct GeneratedMesh {
    /// The geometry.
    pub mesh: SharedMesh,
    surfaces: Arc<[Surface]>,
    names: Arc<[(Surface, String)]>,
    extra: Arc<[Surface]>,
}

impl GeneratedMesh {
    /// A generated mesh with its face labels (`surfaces[f]` is the role of face `f`).
    pub fn new(mesh: SharedMesh, surfaces: Vec<Surface>) -> Self {
        Self {
            mesh,
            surfaces: surfaces.into(),
            names: Arc::new([]),
            extra: Arc::new([]),
        }
    }

    /// Also asks for the materials of `surfaces`, though no face of the mesh carries them (the
    /// buildings of a city are drawn apart from its ground).
    pub fn with_extra(mut self, surfaces: &[Surface]) -> Self {
        self.extra = surfaces.into();
        self
    }

    /// Sets the display name of the material of each surface (user-facing text, so the caller
    /// translates it); a surface without a name is called by its id.
    pub fn named(mut self, names: impl IntoIterator<Item = (Surface, String)>) -> Self {
        self.names = names.into_iter().collect();
        self
    }

    /// The role of each face.
    pub fn surfaces(&self) -> &[Surface] {
        &self.surfaces
    }

    fn name_of(&self, surface: Surface) -> String {
        self.names
            .iter()
            .find(|(s, _)| *s == surface)
            .map_or_else(|| surface.id().to_owned(), |(_, n)| n.clone())
    }

    fn needs_materials(&self) -> bool {
        self.surfaces
            .iter()
            .chain(&*self.extra)
            .any(|&s| s != Surface::Hull)
    }
}

impl From<SharedMesh> for GeneratedMesh {
    /// A mesh without labels: no material is created.
    fn from(mesh: SharedMesh) -> Self {
        Self::new(mesh, Vec::new())
    }
}

/// The default look of a surface (the user can change it afterwards).
fn look(surface: Surface, name: String) -> Material {
    let mut m = Material::new(name);
    let (color, metallic, roughness, emission, strength) = match surface {
        Surface::Hull => ([0.55, 0.58, 0.63], 0.6, 0.45, [0.0; 3], 1.0),
        Surface::Trim => ([0.27, 0.29, 0.33], 0.5, 0.6, [0.0; 3], 1.0),
        Surface::Window => ([0.9, 0.8, 0.55], 0.0, 0.3, [1.0, 0.7, 0.3], 1.5),
        Surface::Port => ([0.8, 0.1, 0.1], 0.0, 0.3, [1.0, 0.03, 0.03], 2.5),
        Surface::Starboard => ([0.1, 0.8, 0.15], 0.0, 0.3, [0.03, 1.0, 0.08], 2.5),
        Surface::Glow => ([0.5, 0.7, 1.0], 0.0, 0.3, [0.25, 0.55, 1.0], 3.0),
        Surface::Beacon => ([1.0, 1.0, 1.0], 0.0, 0.3, [1.0, 1.0, 1.0], 2.5),
    };
    (m.base_color, m.metallic, m.roughness) = (color, metallic, roughness);
    (m.emission, m.emission_strength) = (emission, strength);
    m
}

/// What applying a style did, to undo (and redo) it exactly.
#[derive(Debug, Clone, Default)]
pub(crate) struct Styled {
    /// Material of each surface used (existing ones reused, missing ones created).
    pub by_surface: Vec<(Surface, MaterialId)>,
    /// The materials that did not exist and were added to the library.
    created: Vec<(MaterialId, Material)>,
}

impl Styled {
    /// Finds or creates the materials of `generated`, adds the new ones to the library and
    /// returns them with the per-face overrides (the hull is not overridden: it is the object's
    /// own material, see [`Styled::hull`]). Redoing reuses the same ids.
    pub fn apply(
        &mut self,
        scene: &mut Scene,
        generated: &GeneratedMesh,
    ) -> Result<BTreeMap<u32, MaterialId>, SceneError> {
        if !generated.needs_materials() {
            return Ok(BTreeMap::new());
        }
        if self.by_surface.is_empty() {
            self.resolve(scene, generated)?;
        }
        if scene.materials.len() + self.created.len() > MAX_MATERIALS {
            return Err(invalid(format!("at most {MAX_MATERIALS} materials")));
        }
        for (id, material) in &self.created {
            scene.materials.insert(*id, material.clone());
            scene.raise_next_material(id.raw() + 1);
        }
        let of = |s: Surface| {
            self.by_surface
                .iter()
                .find(|(k, _)| *k == s)
                .map(|(_, m)| *m)
        };
        Ok(generated
            .surfaces()
            .iter()
            .enumerate()
            .filter(|&(_, &s)| s != Surface::Hull)
            .filter_map(|(f, &s)| of(s).map(|m| (f as u32, m)))
            .collect())
    }

    /// Material of each surface the style resolved (empty when the mesh needs none).
    pub fn by_surface(&self) -> Vec<(Surface, MaterialId)> {
        self.by_surface.clone()
    }

    /// The material of the hull, if the style has one.
    pub fn hull(&self) -> Option<MaterialId> {
        self.by_surface
            .iter()
            .find(|(s, _)| *s == Surface::Hull)
            .map(|(_, m)| *m)
    }

    /// Removes the materials this style created.
    pub fn undo(&self, scene: &mut Scene) {
        for (id, _) in &self.created {
            scene.materials.remove(id);
        }
    }

    fn resolve(&mut self, scene: &mut Scene, generated: &GeneratedMesh) -> Result<(), SceneError> {
        let mut used: Vec<Surface> = generated
            .surfaces()
            .iter()
            .chain(&*generated.extra)
            .copied()
            .collect();
        used.sort();
        used.dedup();
        for surface in used {
            let name = generated.name_of(surface);
            let existing = scene
                .materials
                .iter()
                .find(|(_, m)| m.name == name)
                .map(|(&id, _)| id);
            let id = match existing {
                Some(id) => id,
                None => {
                    let material = look(surface, name);
                    material.validate().map_err(invalid)?;
                    let id = scene.allocate_material_id();
                    self.created.push((id, material));
                    id
                }
            };
            self.by_surface.push((surface, id));
        }
        Ok(())
    }
}
