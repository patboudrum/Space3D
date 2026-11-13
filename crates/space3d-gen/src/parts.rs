//! Assembling several meshes into one.

use glam::DMat4;
use space3d_mesh::{HalfEdgeMesh, MeshError};

/// Collects transformed copies of meshes into a single mesh of several shells.
///
/// The parts keep their own vertices (nothing is welded), so overlapping parts stay valid
/// manifold shells of one object.
#[derive(Debug, Default)]
pub struct MeshBuilder {
    positions: Vec<glam::DVec3>,
    faces: Vec<Vec<u32>>,
}

impl MeshBuilder {
    /// An empty builder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `mesh` moved by `transform`; the winding is flipped if the transform mirrors.
    pub fn push(&mut self, mesh: &HalfEdgeMesh, transform: DMat4) {
        let (positions, faces) = mesh.to_polygons();
        let offset = self.positions.len() as u32;
        self.positions
            .extend(positions.iter().map(|&p| transform.transform_point3(p)));
        let mirrored = transform.determinant() < 0.0;
        for face in faces {
            let mut face: Vec<u32> = face.iter().map(|&i| i + offset).collect();
            if mirrored {
                face.reverse();
            }
            self.faces.push(face);
        }
    }

    /// Number of parts' faces so far.
    pub fn face_count(&self) -> usize {
        self.faces.len()
    }

    /// The combined mesh.
    pub fn build(self) -> Result<HalfEdgeMesh, MeshError> {
        HalfEdgeMesh::from_polygons(&self.positions, &self.faces)
    }
}
