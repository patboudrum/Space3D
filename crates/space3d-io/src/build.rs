//! Building a half-edge mesh from the face soup a model file describes.

use std::collections::{HashMap, HashSet};

use glam::DVec3;
use space3d_core::{HalfEdgeMesh, MeshError};
use space3d_mesh::repair_polygons;

use crate::exchange::ModelIoError;

/// One texture coordinate.
pub(crate) type Uv = [f32; 2];

/// A mesh built from a face soup.
pub(crate) struct BuiltMesh {
    pub mesh: Option<HalfEdgeMesh>,
    /// The input was not manifold and was repaired: faces re-wound, vertices split.
    pub repaired: bool,
    /// The faces could not share vertices (non-manifold input beyond repair): each stands alone.
    pub split: bool,
    pub dropped: usize,
    /// For each face of `mesh`, the index of the polygon it was built from.
    pub kept: Vec<usize>,
}

/// [`build_mesh_with_uvs`] for a soup without texture coordinates.
pub(crate) fn build_mesh(
    positions: &[DVec3],
    polygons: &[Vec<u32>],
) -> Result<BuiltMesh, ModelIoError> {
    build_mesh_with_uvs(positions, polygons, None)
}

/// Welds equal positions, drops degenerate faces and builds a half-edge mesh.
///
/// `polygons` index into `positions` (callers guarantee the indices are in range). Only the
/// vertices that faces use are kept. If the welded mesh is not manifold (an edge shared by three
/// faces, neighbouring faces wound oppositely, a pinched vertex...), it is repaired
/// ([`repair_polygons`]); if even that is refused, the faces are kept as unconnected polygons
/// instead of failing the whole import.
///
/// `uvs`, when given, holds one UV per corner of each polygon (same shape as `polygons`); they
/// follow the corners through welding, re-winding and splitting and end up stored in the mesh.
/// A shape that does not match, or a coordinate that is not finite, leaves the mesh without UVs.
pub(crate) fn build_mesh_with_uvs(
    positions: &[DVec3],
    polygons: &[Vec<u32>],
    uvs: Option<&[Vec<Uv>]>,
) -> Result<BuiltMesh, ModelIoError> {
    let uvs = uvs.filter(|u| {
        u.len() == polygons.len() && u.iter().zip(polygons).all(|(u, p)| u.len() == p.len())
    });
    let mut welded: Vec<DVec3> = Vec::new();
    let mut by_position: HashMap<[u64; 3], u32> = HashMap::new();
    let mut by_source: HashMap<u32, u32> = HashMap::new();
    let mut faces: Vec<Vec<u32>> = Vec::with_capacity(polygons.len());
    let mut face_uvs: Vec<Vec<Uv>> = Vec::new();
    let mut kept: Vec<usize> = Vec::with_capacity(polygons.len());
    let mut dropped = 0;
    for (source_polygon, polygon) in polygons.iter().enumerate() {
        let mut face: Vec<u32> = Vec::with_capacity(polygon.len());
        let mut corner_uvs: Vec<Uv> = Vec::new();
        for (k, &source) in polygon.iter().enumerate() {
            let index = match by_source.get(&source) {
                Some(&i) => i,
                None => {
                    let p = positions[source as usize];
                    if !p.is_finite() {
                        return Err(ModelIoError::NotFinite { node: None });
                    }
                    // `+ 0.0` turns -0.0 into 0.0 so both weld.
                    let key = [
                        (p.x + 0.0).to_bits(),
                        (p.y + 0.0).to_bits(),
                        (p.z + 0.0).to_bits(),
                    ];
                    let next = welded.len() as u32;
                    let i = *by_position.entry(key).or_insert_with(|| {
                        welded.push(p);
                        next
                    });
                    by_source.insert(source, i);
                    i
                }
            };
            if face.last() != Some(&index) {
                face.push(index);
                if let Some(uvs) = uvs {
                    corner_uvs.push(uvs[source_polygon][k]);
                }
            }
        }
        if face.len() > 1 && face.first() == face.last() {
            face.pop();
            corner_uvs.pop();
        }
        let distinct = face.iter().collect::<HashSet<_>>().len();
        if face.len() < 3 || distinct != face.len() {
            dropped += 1;
        } else {
            faces.push(face);
            face_uvs.push(corner_uvs);
            kept.push(source_polygon);
        }
    }
    if faces.is_empty() {
        return Ok(BuiltMesh {
            mesh: None,
            repaired: false,
            split: false,
            dropped,
            kept,
        });
    }
    // The UVs go in half-edge order, faces one after the other (corners reversed where the
    // repair re-wound a face).
    let attach = |mut mesh: HalfEdgeMesh, flipped: &[bool]| {
        if uvs.is_some() {
            let flat: Vec<Uv> = face_uvs
                .iter()
                .zip(flipped)
                .flat_map(|(face, &flip)| {
                    let mut face = face.clone();
                    if flip {
                        face.reverse();
                    }
                    face
                })
                .collect();
            mesh.set_corner_uvs(flat);
        }
        mesh
    };
    let none = vec![false; faces.len()];
    let too_large = ModelIoError::Mesh;
    match HalfEdgeMesh::from_polygons(&welded, &faces) {
        Ok(mesh) => Ok(BuiltMesh {
            mesh: Some(attach(mesh, &none)),
            repaired: false,
            split: false,
            dropped,
            kept,
        }),
        Err(MeshError::TooLarge) => Err(too_large(MeshError::TooLarge)),
        Err(_) => {
            if let Ok(repaired) = repair_polygons(&welded, &faces) {
                return Ok(BuiltMesh {
                    repaired: repaired.changed(),
                    mesh: Some(attach(repaired.mesh, &repaired.flipped)),
                    split: false,
                    dropped,
                    kept,
                });
            }
            // Every face gets its own vertices: always valid, never connected.
            let mut soup = Vec::new();
            let separate: Vec<Vec<u32>> = faces
                .iter()
                .map(|face| {
                    face.iter()
                        .map(|&v| {
                            soup.push(welded[v as usize]);
                            (soup.len() - 1) as u32
                        })
                        .collect()
                })
                .collect();
            let mesh = HalfEdgeMesh::from_polygons(&soup, &separate).map_err(too_large)?;
            Ok(BuiltMesh {
                mesh: Some(attach(mesh, &none)),
                repaired: false,
                split: true,
                dropped,
                kept,
            })
        }
    }
}
