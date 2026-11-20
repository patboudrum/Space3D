//! The built-in scene commands.

use space3d_gen::Recipe;
use space3d_mesh::Modifier;
use space3d_spacekit::{LightParams, PlanetParams, StarParams, VolumeParams};

use crate::command::Command;
use crate::modifiers::Evaluated;
use crate::scene::{Node, NodeId, NodeKind, Scene, SceneError, Subtree, Transform};
use crate::shared_mesh::SharedMesh;
use crate::surface_style::{GeneratedMesh, Styled};

/// Creates a node (id reserved beforehand with [`Scene::allocate_id`] so the caller knows it).
#[derive(Debug, Clone)]
pub struct AddNode {
    id: NodeId,
    name: String,
    kind: NodeKind,
    transform: Transform,
    parent: Option<NodeId>,
    generated: Option<(Recipe, GeneratedMesh)>,
    planet: Option<PlanetParams>,
    star: Option<StarParams>,
    light: Option<LightParams>,
    volume: Option<VolumeParams>,
    styled: Styled,
}

impl AddNode {
    /// A new root node.
    pub fn new(id: NodeId, name: impl Into<String>, kind: NodeKind) -> Self {
        Self {
            id,
            name: name.into(),
            kind,
            transform: Transform::IDENTITY,
            parent: None,
            generated: None,
            planet: None,
            star: None,
            light: None,
            volume: None,
            styled: Styled::default(),
        }
    }

    /// Makes the node a generated object: `mesh` (built from `recipe`, see
    /// [`generate_mesh`](crate::generate_mesh)) is its geometry and `recipe` stays attached so
    /// it can be re-rolled. The node must be a mesh node.
    pub fn with_generated(mut self, recipe: Recipe, mesh: impl Into<GeneratedMesh>) -> Self {
        self.generated = Some((recipe, mesh.into()));
        self
    }

    /// Makes the node a procedural planet. It must be a mesh node (a sphere, which stays the
    /// shape selection and the gizmo use); refused when the command runs if a value is out of
    /// range.
    pub fn with_planet(mut self, planet: PlanetParams) -> Self {
        self.planet = Some(planet);
        self
    }

    /// Makes the node a star (see [`Self::with_planet`]: a mesh node, a sphere in practice).
    /// Refused when the command runs if a value is out of range or the node is also a planet.
    pub fn with_star(mut self, star: StarParams) -> Self {
        self.star = Some(star);
        self
    }

    /// Makes the node a light. It must be a group; refused when the command runs if it is not
    /// or a value is out of range.
    pub fn with_light(mut self, light: LightParams) -> Self {
        self.light = Some(light);
        self
    }

    /// Makes the node a local volume of haze. It must be a group and not also a light; refused
    /// when the command runs otherwise, or if a value is out of range.
    pub fn with_volume(mut self, volume: VolumeParams) -> Self {
        self.volume = Some(volume);
        self
    }

    /// Creates the node as the last child of `parent` instead of a root.
    pub fn under(mut self, parent: Option<NodeId>) -> Self {
        self.parent = parent;
        self
    }

    /// Gives the node an initial local transform.
    pub fn with_transform(mut self, transform: Transform) -> Self {
        self.transform = transform;
        self
    }
}

impl Command for AddNode {
    fn label_key(&self) -> &'static str {
        "scene.add_node"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let mut node = Node::new(self.id, self.name.clone(), self.kind);
        node.transform = self.transform;
        if let Some(planet) = self.planet {
            if !matches!(self.kind, NodeKind::Mesh(_)) {
                return Err(SceneError::NotAMesh(self.id));
            }
            planet
                .validate()
                .map_err(|e| SceneError::InvalidPlanet(e.to_string()))?;
            node.planet = Some(planet);
        }
        if let Some(star) = self.star {
            if !matches!(self.kind, NodeKind::Mesh(_)) || self.planet.is_some() {
                return Err(SceneError::NotAMesh(self.id));
            }
            star.validate()
                .map_err(|e| SceneError::InvalidStar(e.to_string()))?;
            node.star = Some(star);
        }
        if let Some(light) = self.light {
            if self.kind != NodeKind::Group {
                return Err(SceneError::InvalidLight(
                    "only a group can be a light".into(),
                ));
            }
            light
                .validate()
                .map_err(|e| SceneError::InvalidLight(e.to_string()))?;
            node.light = Some(light);
        }
        if let Some(volume) = self.volume {
            if self.kind != NodeKind::Group || self.light.is_some() {
                return Err(SceneError::InvalidVolume(
                    "only a group that is not a light can be a volume".into(),
                ));
            }
            volume
                .validate()
                .map_err(|e| SceneError::InvalidVolume(e.to_string()))?;
            node.volume = Some(volume);
        }
        if let Some((recipe, generated)) = &self.generated {
            if !matches!(self.kind, NodeKind::Mesh(_)) {
                return Err(SceneError::NotAMesh(self.id));
            }
            node.edited = Some(generated.mesh.clone());
            node.generator = Some(recipe.clone());
            node.face_materials = self.styled.apply(scene, generated)?;
            node.material = self.styled.hull();
            node.surface_materials = self.styled.by_surface();
        }
        let inserted = scene.insert_subtree(self.parent, usize::MAX, vec![node]);
        if inserted.is_err() {
            self.styled.undo(scene);
        }
        inserted
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        scene.remove_subtree(self.id).map(drop)?;
        self.styled.undo(scene);
        Ok(())
    }
}

/// Deletes a node and all its descendants.
#[derive(Debug, Clone)]
pub struct RemoveNode {
    id: NodeId,
    removed: Option<Subtree>,
}

impl RemoveNode {
    /// Deletes `id` (and its subtree).
    pub fn new(id: NodeId) -> Self {
        Self { id, removed: None }
    }
}

impl Command for RemoveNode {
    fn label_key(&self) -> &'static str {
        "scene.remove_node"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        self.removed = Some(scene.remove_subtree(self.id)?);
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let subtree = self.removed.as_ref().ok_or(SceneError::NotApplied)?;
        scene.restore_subtree(subtree)
    }
}

/// Renames a node.
#[derive(Debug, Clone)]
pub struct RenameNode {
    id: NodeId,
    new_name: String,
    old_name: Option<String>,
}

impl RenameNode {
    /// Renames `id` to `new_name`.
    pub fn new(id: NodeId, new_name: impl Into<String>) -> Self {
        Self {
            id,
            new_name: new_name.into(),
            old_name: None,
        }
    }
}

impl Command for RenameNode {
    fn label_key(&self) -> &'static str {
        "scene.rename_node"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let node = scene.node_mut(self.id)?;
        self.old_name = Some(std::mem::replace(&mut node.name, self.new_name.clone()));
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let old = self.old_name.clone().ok_or(SceneError::NotApplied)?;
        scene.node_mut(self.id)?.name = old;
        Ok(())
    }
}

/// Sets the local transform of a node.
#[derive(Debug, Clone)]
pub struct SetTransform {
    id: NodeId,
    new: Transform,
    old: Option<Transform>,
}

impl SetTransform {
    /// Sets the local transform of `id`.
    pub fn new(id: NodeId, transform: Transform) -> Self {
        Self {
            id,
            new: transform,
            old: None,
        }
    }

    /// Records a change that was already previewed: undo restores `previous` rather than the
    /// transform found when the command is applied (used by interactive drags).
    pub fn from_to(id: NodeId, previous: Transform, new: Transform) -> Self {
        Self {
            id,
            new,
            old: Some(previous),
        }
    }
}

impl Command for SetTransform {
    fn label_key(&self) -> &'static str {
        "scene.set_transform"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let node = scene.node_mut(self.id)?;
        let current = std::mem::replace(&mut node.transform, self.new);
        self.old.get_or_insert(current);
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let old = self.old.ok_or(SceneError::NotApplied)?;
        scene.node_mut(self.id)?.transform = old;
        Ok(())
    }
}

/// Moves a node under another parent (or to the root level).
#[derive(Debug, Clone)]
pub struct ReparentNode {
    id: NodeId,
    parent: Option<NodeId>,
    index: usize,
    previous: Option<(Option<NodeId>, usize)>,
}

impl ReparentNode {
    /// Moves `id` to the end of `parent`'s children (`None` = root level).
    pub fn new(id: NodeId, parent: Option<NodeId>) -> Self {
        Self::at(id, parent, usize::MAX)
    }

    /// Moves `id` to position `index` among `parent`'s children (clamped).
    pub fn at(id: NodeId, parent: Option<NodeId>, index: usize) -> Self {
        Self {
            id,
            parent,
            index,
            previous: None,
        }
    }
}

impl Command for ReparentNode {
    fn label_key(&self) -> &'static str {
        "scene.reparent_node"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        self.previous = Some(scene.move_node(self.id, self.parent, self.index)?);
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let (parent, index) = self.previous.ok_or(SceneError::NotApplied)?;
        scene.move_node(self.id, parent, index).map(drop)
    }
}

/// Replaces the mesh of a mesh node with an edited one (extrude, inset, bevel...). A generated
/// node is detached from its generator (undo re-attaches it).
#[derive(Debug, Clone)]
pub struct SetMesh {
    id: NodeId,
    new: SharedMesh,
    /// Mesh and evaluated mesh before the command ran: `Some((None, _))` means the node was
    /// still its primitive.
    old: Option<(Option<SharedMesh>, Option<Evaluated>, Option<Recipe>)>,
}

impl SetMesh {
    /// Makes `mesh` the base geometry of node `id` (its modifiers are re-evaluated on it).
    pub fn new(id: NodeId, mesh: SharedMesh) -> Self {
        Self {
            id,
            new: mesh,
            old: None,
        }
    }
}

impl Command for SetMesh {
    fn label_key(&self) -> &'static str {
        "scene.edit_mesh"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let node = scene.node_mut(self.id)?;
        if !matches!(node.kind, NodeKind::Mesh(_)) {
            return Err(SceneError::NotAMesh(self.id));
        }
        let old_evaluated = node.evaluated.take();
        let old_mesh = node.edited.replace(self.new.clone());
        // A hand-edited mesh no longer is what the recipe describes.
        let old_recipe = node.generator.take();
        node.refresh_evaluation();
        self.old = Some((old_mesh, old_evaluated, old_recipe));
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let (mesh, evaluated, recipe) = self.old.take().ok_or(SceneError::NotApplied)?;
        let node = scene.node_mut(self.id)?;
        node.edited = mesh;
        node.evaluated = evaluated;
        node.generator = recipe;
        Ok(())
    }
}

/// Replaces the whole modifier stack of a mesh node (add, remove, reorder or edit a modifier).
///
/// Strict: the new stack must apply cleanly to the node's mesh, otherwise the command is refused
/// and nothing changes (a modifier that *later* becomes inapplicable is skipped, not refused).
#[derive(Debug, Clone)]
pub struct SetModifiers {
    id: NodeId,
    new: Vec<Modifier>,
    old: Option<(Vec<Modifier>, Option<Evaluated>)>,
}

impl SetModifiers {
    /// Makes `modifiers` the stack of node `id`.
    pub fn new(id: NodeId, modifiers: Vec<Modifier>) -> Self {
        Self {
            id,
            new: modifiers,
            old: None,
        }
    }
}

impl Command for SetModifiers {
    fn label_key(&self) -> &'static str {
        "scene.edit_modifiers"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let node = scene.node(self.id).ok_or(SceneError::NotFound(self.id))?;
        let base = node.base_mesh().ok_or(SceneError::NotAMesh(self.id))?;
        // Booleans read the other objects of the scene: it is evaluated before the node is borrowed.
        let evaluated = if scene.deferred_booleans() {
            // The booleans are computed by a worker afterwards (`Scene::next_stack_job`).
            scene.evaluated_deferred(self.id, base, &self.new)?
        } else {
            let (evaluation, tools) = scene.evaluate_strict(self.id, base, &self.new)?;
            (self.new.iter().any(|m| m.enabled))
                .then(|| Evaluated::new(evaluation).with_tools(tools))
        };
        let node = scene.node_mut(self.id)?;
        let old_modifiers = std::mem::replace(&mut node.modifiers, self.new.clone());
        let old_evaluated = std::mem::replace(&mut node.evaluated, evaluated);
        self.old = Some((old_modifiers, old_evaluated));
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let (modifiers, evaluated) = self.old.take().ok_or(SceneError::NotApplied)?;
        let node = scene.node_mut(self.id)?;
        node.modifiers = modifiers;
        node.evaluated = evaluated;
        Ok(())
    }
}
