//! Meshes in a project file: written inline, or once in the scene's mesh library when several
//! nodes share the same one (instances), so a file never repeats a geometry (ADR-0167).

use std::collections::HashMap;

use glam::DVec3;
use serde::{Deserialize, Serialize};

use space3d_mesh::HalfEdgeMesh;

use super::ProjectError;
use crate::scene::Scene;
use crate::shared_mesh::SharedMesh;

/// An edited mesh as polygons: positions and faces (vertex indices, counter-clockwise).
#[derive(Serialize, Deserialize)]
pub(super) struct MeshDoc {
    positions: Vec<[f64; 3]>,
    faces: Vec<Vec<u32>>,
    /// The mesh's own texture coordinates, one per corner, faces one after the other (absent
    /// when it has none: the triplanar projection is used).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    uvs: Vec<[f32; 2]>,
    /// The mesh's own shading normals, one per corner like `uvs` (absent when it has none: it is
    /// shaded flat).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    normals: Vec<[f32; 3]>,
}

impl MeshDoc {
    fn from_mesh(mesh: &HalfEdgeMesh) -> Self {
        let (positions, faces) = mesh.to_polygons();
        Self {
            positions: positions.iter().map(|p| p.to_array()).collect(),
            faces,
            uvs: mesh.corner_uvs().unwrap_or_default().to_vec(),
            normals: mesh.corner_normals().unwrap_or_default().to_vec(),
        }
    }

    fn to_shared(&self, what: &str) -> Result<SharedMesh, ProjectError> {
        let positions: Vec<DVec3> = self
            .positions
            .iter()
            .map(|&p| DVec3::from_array(p))
            .collect();
        let mut mesh = HalfEdgeMesh::from_polygons(&positions, &self.faces)
            .and_then(|mesh| mesh.validate().map(|()| mesh))
            .map_err(|e| ProjectError::Invalid(format!("{what} has an invalid mesh: {e}")))?;
        if !self.uvs.is_empty() && !mesh.set_corner_uvs(self.uvs.clone()) {
            return Err(ProjectError::Invalid(format!(
                "{what} has texture coordinates that do not fit its corners"
            )));
        }
        if !self.normals.is_empty() && !mesh.set_corner_normals(self.normals.clone()) {
            return Err(ProjectError::Invalid(format!(
                "{what} has normals that do not fit its corners"
            )));
        }
        Ok(SharedMesh::new(mesh))
    }
}

/// How one node stores its mesh: inline, by library slot, or not at all.
#[derive(Default)]
pub(super) struct Placed {
    pub(super) inline: Option<MeshDoc>,
    pub(super) slot: Option<u32>,
}

/// Decides, while a scene is written, which meshes go to the library: those held by at least two
/// nodes. Slots follow the order of first use, so the output is stable.
pub(super) struct MeshWriter {
    uses: HashMap<u64, usize>,
    slots: HashMap<u64, u32>,
    library: Vec<MeshDoc>,
}

impl MeshWriter {
    pub(super) fn new(scene: &Scene) -> Self {
        let mut uses = HashMap::new();
        for (id, _) in scene.walk() {
            if let Some(mesh) = scene.node(id).and_then(|n| n.edited.as_ref()) {
                *uses.entry(mesh.id()).or_insert(0) += 1;
            }
        }
        Self {
            uses,
            slots: HashMap::new(),
            library: Vec::new(),
        }
    }

    /// Where the mesh of a node goes.
    pub(super) fn place(&mut self, mesh: Option<&SharedMesh>) -> Placed {
        let Some(mesh) = mesh else {
            return Placed::default();
        };
        if self.uses.get(&mesh.id()).copied().unwrap_or(0) < 2 {
            return Placed {
                inline: Some(MeshDoc::from_mesh(mesh)),
                slot: None,
            };
        }
        let slot = *self.slots.entry(mesh.id()).or_insert_with(|| {
            self.library.push(MeshDoc::from_mesh(mesh));
            (self.library.len() - 1) as u32
        });
        Placed {
            inline: None,
            slot: Some(slot),
        }
    }

    /// The shared meshes, in slot order.
    pub(super) fn into_library(self) -> Vec<MeshDoc> {
        self.library
    }
}

/// Builds the library of a file: one [`SharedMesh`] per entry, so every node that names a slot
/// gets the same identity (and the same GPU buffers) back.
pub(super) fn load_library(docs: &[MeshDoc]) -> Result<Vec<SharedMesh>, ProjectError> {
    docs.iter()
        .enumerate()
        .map(|(slot, doc)| doc.to_shared(&format!("library mesh {slot}")))
        .collect()
}

/// The mesh a node stored, inline or by slot; both at once, or an unknown slot, is an error.
pub(super) fn node_mesh(
    node: u64,
    inline: Option<&MeshDoc>,
    slot: Option<u32>,
    library: &[SharedMesh],
) -> Result<Option<SharedMesh>, ProjectError> {
    match (inline, slot) {
        (None, None) => Ok(None),
        (Some(doc), None) => doc.to_shared(&format!("node {node}")).map(Some),
        (None, Some(slot)) => library
            .get(slot as usize)
            .cloned()
            .map(Some)
            .ok_or_else(|| {
                ProjectError::Invalid(format!("node {node} uses unknown library mesh {slot}"))
            }),
        (Some(_), Some(_)) => Err(ProjectError::Invalid(format!(
            "node {node} has both an inline mesh and a library mesh"
        ))),
    }
}
