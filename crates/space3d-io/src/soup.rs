//! What the single-mesh formats (STL, PLY) share: a polygon soup in, a merged world mesh out.
//!
//! Neither format has a hierarchy, materials or lights: a file is one object (or, for ASCII STL,
//! one per `solid`), and an export flattens every mesh of the scene into one, in world space.

use std::sync::Arc;

use glam::{DMat4, DVec3};
use space3d_core::{ImportedNode, Scene, Transform};

use crate::build::build_mesh;
use crate::exchange::{
    ExportSummary, ImportSummary, ImportedModel, MAX_IMPORTED_FACES, ModelIoError, ModelLimit,
};

/// Most vertices a soup may hold (the half-edge mesh indexes them with `u32`, with room to spare).
pub(crate) const MAX_SOUP_VERTICES: usize = u32::MAX as usize / 2;

/// Makes sure one more face / vertex still fits.
pub(crate) fn check_counts(vertices: usize, faces: usize) -> Result<(), ModelIoError> {
    if vertices > MAX_SOUP_VERTICES {
        return Err(ModelIoError::TooLarge(ModelLimit::Vertices));
    }
    if faces > MAX_IMPORTED_FACES {
        return Err(ModelIoError::TooLarge(ModelLimit::Faces));
    }
    Ok(())
}

/// Builds the node of one object from its soup and counts it in `summary`; `None` when every
/// face was degenerate.
pub(crate) fn soup_node(
    name: &str,
    positions: &[DVec3],
    polygons: &[Vec<u32>],
    summary: &mut ImportSummary,
) -> Result<Option<ImportedNode>, ModelIoError> {
    let built = build_mesh(positions, polygons)?;
    summary.dropped_faces += built.dropped;
    let Some(mesh) = built.mesh else {
        return Ok(None);
    };
    summary.meshes += 1;
    summary.faces += mesh.face_count();
    summary.repaired_meshes += usize::from(built.repaired);
    summary.split_meshes += usize::from(built.split);
    Ok(Some(ImportedNode {
        name: name.to_owned(),
        transform: Transform::IDENTITY,
        mesh: Some(Arc::new(mesh)),
        material: None,
        face_materials: Vec::new(),
        light: None,
        children: Vec::new(),
    }))
}

/// The model made of `roots`, or [`ModelIoError::NothingToImport`] when there are none.
pub(crate) fn soup_model(
    roots: Vec<ImportedNode>,
    mut summary: ImportSummary,
) -> Result<ImportedModel, ModelIoError> {
    if roots.is_empty() {
        return Err(ModelIoError::NothingToImport);
    }
    summary.nodes = roots.len();
    Ok(ImportedModel {
        roots,
        camera: None,
        summary,
        ..ImportedModel::default()
    })
}

/// Every mesh of a scene, in world space, as one polygon soup.
pub(crate) struct WorldSoup {
    /// Vertex positions (`f32`, as both formats store them).
    pub positions: Vec<[f32; 3]>,
    /// Faces as indices into `positions`, wound outward.
    pub polygons: Vec<Vec<u32>>,
    /// Meshes merged.
    pub meshes: usize,
}

impl WorldSoup {
    /// Gathers the meshes shown in the scene (modifiers included), each with its world transform.
    pub fn of(scene: &Scene) -> Result<Self, ModelIoError> {
        let mut soup = Self {
            positions: Vec::new(),
            polygons: Vec::new(),
            meshes: 0,
        };
        for (id, _) in scene.walk() {
            let Some(node) = scene.node(id) else { continue };
            let (Some(mesh), Some(world)) = (node.mesh(), scene.world_matrix(id)) else {
                continue;
            };
            let world: DMat4 = world;
            let base = soup.positions.len();
            for &p in mesh.positions() {
                let p = world.transform_point3(p);
                let q = [p.x as f32, p.y as f32, p.z as f32];
                if !p.is_finite() || !q.iter().all(|v| v.is_finite()) {
                    return Err(ModelIoError::NotFinite {
                        node: Some(node.name.clone()),
                    });
                }
                soup.positions.push(q);
            }
            // A mirroring transform turns the faces inside out: wind them back.
            let flip = world.determinant() < 0.0;
            for face in mesh.faces() {
                let mut polygon: Vec<u32> = mesh
                    .face_vertices(face)
                    .iter()
                    .map(|v| (base + v.index()) as u32)
                    .collect();
                if flip {
                    polygon.reverse();
                }
                soup.polygons.push(polygon);
            }
            soup.meshes += 1;
            if soup.positions.len() > MAX_SOUP_VERTICES {
                return Err(ModelIoError::TooLarge(ModelLimit::Vertices));
            }
        }
        if soup.meshes == 0 {
            return Err(ModelIoError::NothingToExport);
        }
        Ok(soup)
    }

    /// Fan triangles of every face, winding kept.
    pub fn triangles(&self) -> impl Iterator<Item = [u32; 3]> + '_ {
        self.polygons
            .iter()
            .flat_map(|p| p[1..].windows(2).map(|w| [p[0], w[0], w[1]]))
    }

    /// What an export of this soup wrote, `faces` being the count the format wrote.
    pub fn summary(&self, faces: usize) -> ExportSummary {
        ExportSummary {
            meshes: self.meshes,
            faces,
            lights: 0,
            camera: false,
            images: 0,
        }
    }
}

/// Refuses a file that would pass 2 GiB.
pub(crate) fn check_size(bytes: u64) -> Result<(), ModelIoError> {
    if bytes > i32::MAX as u64 {
        return Err(ModelIoError::TooLarge(ModelLimit::Geometry));
    }
    Ok(())
}
