//! Assembling several meshes into one.

use glam::DMat4;
use space3d_mesh::{HalfEdgeMesh, MeshError};

use crate::surface::{Generated, Surface};

/// Collects transformed copies of meshes into a single mesh of several shells.
///
/// The parts keep their own vertices (nothing is welded), so overlapping parts stay valid
/// manifold shells of one object.
#[derive(Debug, Default)]
pub struct MeshBuilder {
    positions: Vec<glam::DVec3>,
    faces: Vec<Vec<u32>>,
    surfaces: Vec<Surface>,
}

impl MeshBuilder {
    /// An empty builder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `mesh` moved by `transform` as [`Surface::Hull`]; the winding is flipped if the
    /// transform mirrors.
    pub fn push(&mut self, mesh: &HalfEdgeMesh, transform: DMat4) {
        self.push_as(mesh, transform, Surface::Hull);
    }

    /// Like [`MeshBuilder::push`], labelling every face of the part as `surface`.
    pub fn push_as(&mut self, mesh: &HalfEdgeMesh, transform: DMat4, surface: Surface) {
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
            self.surfaces.push(surface);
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

    /// The combined mesh with the surface of each face (faces keep the order they were pushed).
    pub fn build_surfaces(self) -> Result<Generated, MeshError> {
        let mesh = HalfEdgeMesh::from_polygons(&self.positions, &self.faces)?;
        Ok(Generated {
            mesh,
            surfaces: self.surfaces,
        })
    }
}
