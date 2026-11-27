//! The nodes of the scene graph: what a node is, its transform and its data.

use std::collections::BTreeMap;

use glam::{DMat4, DQuat, DVec3};

use space3d_gen::{Recipe, Surface};
use space3d_mesh::{HalfEdgeMesh, Modifier};
use space3d_spacekit::{LightParams, PlanetParams, StarParams, VolumeParams};

use super::NodeId;
use crate::material::MaterialId;
use crate::modifiers::{Evaluated, evaluate_modifiers};
use crate::primitive::PrimitiveKind;
use crate::shared_mesh::SharedMesh;

/// What a node is. Lights and cameras join later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NodeKind {
    /// Pure container (an "empty").
    Group,
    /// A primitive mesh.
    Mesh(PrimitiveKind),
}

/// Local transform of a node relative to its parent (f64 on the CPU, see CLAUDE.md).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    /// Position in the parent's space.
    pub translation: DVec3,
    /// Orientation.
    pub rotation: DQuat,
    /// Non-uniform scale.
    pub scale: DVec3,
}

impl Transform {
    /// No translation, no rotation, unit scale.
    pub const IDENTITY: Transform = Transform {
        translation: DVec3::ZERO,
        rotation: DQuat::IDENTITY,
        scale: DVec3::ONE,
    };

    /// The identity transform moved to `translation`.
    pub fn from_translation(translation: DVec3) -> Self {
        Self {
            translation,
            ..Self::IDENTITY
        }
    }

    /// The equivalent 4x4 matrix.
    pub fn matrix(&self) -> DMat4 {
        DMat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }
}

impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

/// One node of the scene graph.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// Stable identifier.
    pub id: NodeId,
    /// Display name (not required to be unique).
    pub name: String,
    /// What the node is.
    pub kind: NodeKind,
    /// Local transform.
    pub transform: Transform,
    /// Parent node, `None` for a root.
    pub parent: Option<NodeId>,
    /// Children, in display order.
    pub children: Vec<NodeId>,
    /// The edited mesh of a mesh node; `None` while it is still its untouched primitive.
    pub edited: Option<SharedMesh>,
    /// Non-destructive modifiers applied, in order, on top of the base mesh.
    pub modifiers: Vec<Modifier>,
    /// The base mesh run through `modifiers` (`None` while no modifier is enabled). Kept in sync
    /// by the commands that change the mesh or the stack.
    pub evaluated: Option<Evaluated>,
    /// Material of the whole object (`None` = the default look).
    pub material: Option<MaterialId>,
    /// Per-face overrides of `material`, keyed by face of the **base** mesh. Faces that no longer
    /// exist after an edit are simply ignored.
    pub face_materials: BTreeMap<u32, MaterialId>,
    /// How the base mesh was generated, if it still is the output of a generator. Editing the
    /// mesh by hand (or a boolean) detaches it: the recipe would no longer describe the mesh.
    pub generator: Option<Recipe>,
    /// Material the generator's surface labels turned into, as chosen when the object was
    /// generated. Objects drawn apart from their mesh (a city's buildings) look their materials
    /// up here; renaming a material does not break the link.
    pub surface_materials: Vec<(Surface, MaterialId)>,
    /// Set on a sphere node that is a procedural planet: the viewport draws the planet instead of
    /// the mesh (which stays the sphere that selection and the gizmo use). The radius is the
    /// node's scale.
    pub planet: Option<PlanetParams>,
    /// Set on a sphere node that is a star: the viewport draws a glowing sphere with its lens
    /// flare instead of the mesh. The radius is the node's scale. Never set with `planet`.
    pub star: Option<StarParams>,
    /// Set on a group node that is a light: its position and aim (local `-Z`) come from the
    /// node's transform. Only groups can be lights.
    pub light: Option<LightParams>,
    /// Set on a group node that is a local volume of haze: the node's transform places and
    /// scales the unit shape. Only groups can be volumes; never set with `light`.
    pub volume: Option<VolumeParams>,
}

impl Node {
    /// A detached node without children.
    pub fn new(id: NodeId, name: impl Into<String>, kind: NodeKind) -> Self {
        Self {
            id,
            name: name.into(),
            kind,
            transform: Transform::IDENTITY,
            parent: None,
            children: Vec::new(),
            edited: None,
            modifiers: Vec::new(),
            evaluated: None,
            material: None,
            face_materials: BTreeMap::new(),
            generator: None,
            surface_materials: Vec::new(),
            planet: None,
            star: None,
            light: None,
            volume: None,
        }
    }

    /// The material shown on face `base_face` of the base mesh: its override, else the object's.
    pub fn material_of_face(&self, base_face: u32) -> Option<MaterialId> {
        self.face_materials
            .get(&base_face)
            .copied()
            .or(self.material)
    }

    /// The mesh to draw and pick: the base mesh run through the modifiers. `None` for non-meshes.
    pub fn shared_mesh(&self) -> Option<&SharedMesh> {
        match &self.evaluated {
            Some(evaluated) => Some(&evaluated.mesh),
            None => self.base_shared_mesh(),
        }
    }

    /// The mesh that operators and gizmos edit: the edited one, else the primitive's, before any
    /// modifier. `None` for non-meshes.
    pub fn base_shared_mesh(&self) -> Option<&SharedMesh> {
        match self.kind {
            NodeKind::Mesh(primitive) => Some(self.edited.as_ref().unwrap_or(primitive.shared())),
            _ => None,
        }
    }

    /// Geometry to draw and pick (see [`Node::shared_mesh`]).
    pub fn mesh(&self) -> Option<&HalfEdgeMesh> {
        self.shared_mesh().map(SharedMesh::mesh)
    }

    /// Geometry that operators and gizmos edit (see [`Node::base_shared_mesh`]).
    pub fn base_mesh(&self) -> Option<&HalfEdgeMesh> {
        self.base_shared_mesh().map(SharedMesh::mesh)
    }

    /// Centre of a face of the base mesh in the node's local space (`None` if there is no such face).
    pub fn face_centroid(&self, face: u32) -> Option<DVec3> {
        let mesh = self.base_mesh()?;
        ((face as usize) < mesh.face_count())
            .then(|| mesh.face_centroid(space3d_mesh::FaceId::from_index(face as usize)))
    }

    /// Face of the base mesh behind face `face` of [`Node::mesh`]; `None` for a face no base face
    /// produced (what a boolean builds).
    pub fn base_face(&self, face: u32) -> Option<u32> {
        match &self.evaluated {
            Some(evaluated) => evaluated.base_face(face),
            None => Some(face),
        }
    }

    /// Face of [`Node::mesh`] that shows base face `face`, if it is shown at all.
    pub fn display_face(&self, face: u32) -> Option<u32> {
        match &self.evaluated {
            Some(evaluated) => evaluated.display_face(face),
            None => Some(face),
        }
    }

    /// Recomputes `evaluated` from the base mesh and the modifiers.
    pub(crate) fn refresh_evaluation(&mut self) {
        self.evaluated = self
            .base_mesh()
            .and_then(|base| evaluate_modifiers(base, &self.modifiers));
    }
}
