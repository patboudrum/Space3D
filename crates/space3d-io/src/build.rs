//! Building a half-edge mesh from the face soup a model file describes.

use std::collections::{HashMap, HashSet};

use glam::DVec3;
use space3d_core::{HalfEdgeMesh, MeshError};
use space3d_mesh::repair_polygons;

use crate::exchange::ModelIoError;

/// One texture coordinate.
pub(crate) type Uv = [f32; 2];

/// One shading normal.
pub(crate) type Normal = [f32; 3];

/// One per-corner attribute (UVs or normals) of the polygons being built: the source values, and
/// what the kept faces collected from them. Follows the corners through welding and re-winding.
struct Layer<'a, T> {
    source: Option<&'a [Vec<T>]>,
    current: Vec<T>,
    faces: Vec<Vec<T>>,
}

impl<'a, T: Copy> Layer<'a, T> {
    /// A layer over `source`, switched off when it does not have the shape of `polygons`.
    fn new(source: Option<&'a [Vec<T>]>, polygons: &[Vec<u32>]) -> Self {
        let source = source.filter(|s| {
            s.len() == polygons.len() && s.iter().zip(polygons).all(|(s, p)| s.len() == p.len())
        });
        Self {
            source,
            current: Vec::new(),
            faces: Vec::new(),
        }
    }

    /// Takes the value of corner `k` of source polygon `polygon`.
    fn take(&mut self, polygon: usize, k: usize) {
        if let Some(source) = self.source {
            self.current.push(source[polygon][k]);
        }
    }

    /// The face closed on its first corner: its last value goes too.
    fn drop_last(&mut self) {
        self.current.pop();
    }

    /// Ends the face: keeps what it collected, or forgets it.
    fn end_face(&mut self, kept: bool) {
        let values = std::mem::take(&mut self.current);
        if kept {
            self.faces.push(values);
        }
    }

    /// The values in half-edge order, faces one after the other (corners reversed where the
    /// repair re-wound a face); `None` when the layer is off.
    fn flat(&self, flipped: &[bool]) -> Option<Vec<T>> {
        self.source?;
        Some(
            self.faces
                .iter()
                .zip(flipped)
                .flat_map(|(face, &flip)| {
                    let mut face = face.clone();
                    if flip {
                        face.reverse();
                    }
                    face
                })
                .collect(),
        )
    }
}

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

/// [`build_mesh_with_corners`] for a soup without texture coordinates or normals.
pub(crate) fn build_mesh(
    positions: &[DVec3],
    polygons: &[Vec<u32>],
) -> Result<BuiltMesh, ModelIoError> {
    build_mesh_with_corners(positions, polygons, None, None)
}

/// Welds equal positions, drops degenerate faces and builds a half-edge mesh.
///
/// `polygons` index into `positions` (callers guarantee the indices are in range). Only the
/// vertices that faces use are kept. If the welded mesh is not manifold (an edge shared by three
/// faces, neighbouring faces wound oppositely, a pinched vertex...), it is repaired
/// ([`repair_polygons`]); if even that is refused, the faces are kept as unconnected polygons
/// instead of failing the whole import.
///
/// `uvs` and `normals`, when given, hold one value per corner of each polygon (same shape as
/// `polygons`); they follow the corners through welding, re-winding and splitting and end up
/// stored in the mesh. A shape that does not match, or a value that is not finite, leaves the
/// mesh without that layer.
pub(crate) fn build_mesh_with_corners(
    positions: &[DVec3],
    polygons: &[Vec<u32>],
    uvs: Option<&[Vec<Uv>]>,
    normals: Option<&[Vec<Normal>]>,
) -> Result<BuiltMesh, ModelIoError> {
    let mut uvs = Layer::new(uvs, polygons);
    let mut normals = Layer::new(normals, polygons);
    let mut welded: Vec<DVec3> = Vec::new();
    let mut by_position: HashMap<[u64; 3], u32> = HashMap::new();
    let mut by_source: HashMap<u32, u32> = HashMap::new();
    let mut faces: Vec<Vec<u32>> = Vec::with_capacity(polygons.len());
    let mut kept: Vec<usize> = Vec::with_capacity(polygons.len());
    let mut dropped = 0;
    for (source_polygon, polygon) in polygons.iter().enumerate() {
        let mut face: Vec<u32> = Vec::with_capacity(polygon.len());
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
                uvs.take(source_polygon, k);
                normals.take(source_polygon, k);
            }
        }
        if face.len() > 1 && face.first() == face.last() {
            face.pop();
            uvs.drop_last();
            normals.drop_last();
        }
        let distinct = face.iter().collect::<HashSet<_>>().len();
        let keep = face.len() >= 3 && distinct == face.len();
        uvs.end_face(keep);
        normals.end_face(keep);
        if keep {
            faces.push(face);
            kept.push(source_polygon);
        } else {
            dropped += 1;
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
    // The layers go in half-edge order, faces one after the other.
    let attach = |mut mesh: HalfEdgeMesh, flipped: &[bool]| {
        if let Some(flat) = uvs.flat(flipped) {
            mesh.set_corner_uvs(flat);
        }
        if let Some(flat) = normals.flat(flipped) {
            mesh.set_corner_normals(flat);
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
