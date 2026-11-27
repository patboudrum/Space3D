//! The command that creates a node, with everything a node can be born with.

use space3d_gen::Recipe;
use space3d_spacekit::{LightParams, PlanetParams, StarParams, VolumeParams};

use crate::command::Command;
use crate::scene::{Node, NodeId, NodeKind, Scene, SceneError, Transform};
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
