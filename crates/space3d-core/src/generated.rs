//! Generated objects: building their mesh from a [`Recipe`] and re-generating them in place.

use std::collections::BTreeMap;

use space3d_gen::{Recipe, Surface};

use crate::command::Command;
use crate::material::MaterialId;
use crate::modifiers::Evaluated;
use crate::scene::{NodeId, NodeKind, Scene, SceneError};
use crate::shared_mesh::SharedMesh;
use crate::surface_style::{GeneratedMesh, Styled};

/// Runs the generator of `recipe` and wraps the result for the scene. The scene is not touched:
/// pass the result to [`AddNode::with_generated`](crate::AddNode::with_generated) or
/// [`SetGenerated`].
pub fn generate_mesh(recipe: &Recipe) -> Result<GeneratedMesh, SceneError> {
    let fail = |e: space3d_gen::GenError| SceneError::Generation(e.to_string());
    let extra = recipe.definition().map_err(fail)?.extra_surfaces();
    recipe
        .generate_surfaces()
        .map(|g| GeneratedMesh::new(SharedMesh::new(g.mesh), g.surfaces).with_extra(extra))
        .map_err(fail)
}

/// What [`SetGenerated`] replaced, to put it back on undo.
#[derive(Debug, Clone)]
struct Replaced {
    recipe: Recipe,
    mesh: Option<SharedMesh>,
    evaluated: Option<Evaluated>,
    face_materials: BTreeMap<u32, MaterialId>,
    material: Option<MaterialId>,
    surface_materials: Vec<(Surface, MaterialId)>,
}

/// Replaces a generated node's recipe and mesh (re-roll, parameter change). The modifier stack
/// and the object's material are kept; per-face materials are dropped because the faces of the
/// new mesh are unrelated to the old ones, then rebuilt from the new mesh's surface labels (see
/// [`GeneratedMesh`]).
///
/// Refused, leaving the scene untouched, if the node is missing or does not come from a generator
/// (turning a hand-made object into a generated one would silently destroy it).
#[derive(Debug, Clone)]
pub struct SetGenerated {
    id: NodeId,
    recipe: Recipe,
    generated: GeneratedMesh,
    styled: Styled,
    old: Option<Replaced>,
}

impl SetGenerated {
    /// Makes `recipe` / `mesh` (see [`generate_mesh`]) the content of node `id`.
    pub fn new(id: NodeId, recipe: Recipe, mesh: impl Into<GeneratedMesh>) -> Self {
        Self {
            id,
            recipe,
            generated: mesh.into(),
            styled: Styled::default(),
            old: None,
        }
    }
}

impl Command for SetGenerated {
    fn label_key(&self) -> &'static str {
        "scene.generate"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let node = scene.node_mut(self.id)?;
        if !matches!(node.kind, NodeKind::Mesh(_)) {
            return Err(SceneError::NotAMesh(self.id));
        }
        let old_recipe = node.generator.take().ok_or_else(|| {
            SceneError::Generation("the object does not come from a generator".into())
        })?;
        let old = Replaced {
            recipe: old_recipe,
            mesh: node.edited.replace(self.generated.mesh.clone()),
            evaluated: node.evaluated.take(),
            face_materials: std::mem::take(&mut node.face_materials),
            material: node.material,
            surface_materials: std::mem::take(&mut node.surface_materials),
        };
        node.generator = Some(self.recipe.clone());
        node.refresh_evaluation();
        // Materials are added after the node is borrowed; a failure puts everything back.
        match self.styled.apply(scene, &self.generated) {
            Ok(faces) => {
                let node = scene.node_mut(self.id)?;
                node.face_materials = faces;
                node.surface_materials = self.styled.by_surface();
                // The user's own choice of object material wins over the hull look.
                node.material = old.material.or(self.styled.hull());
                self.old = Some(old);
                Ok(())
            }
            Err(e) => {
                let node = scene.node_mut(self.id)?;
                node.generator = Some(old.recipe);
                node.edited = old.mesh;
                node.evaluated = old.evaluated;
                node.face_materials = old.face_materials;
                node.surface_materials = old.surface_materials;
                Err(e)
            }
        }
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let old = self.old.take().ok_or(SceneError::NotApplied)?;
        let node = scene.node_mut(self.id)?;
        node.generator = Some(old.recipe);
        node.edited = old.mesh;
        node.evaluated = old.evaluated;
        node.face_materials = old.face_materials;
        node.material = old.material;
        node.surface_materials = old.surface_materials;
        self.styled.undo(scene);
        Ok(())
    }
}
