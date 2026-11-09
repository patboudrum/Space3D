//! Array modifier: copies of the mesh placed along a repeated offset.

use glam::DVec3;

use super::{MAX_MODIFIED_FACES, ModifiedMesh, check_vec};
use crate::error::MeshError;
use crate::halfedge::HalfEdgeMesh;

/// Largest number of copies.
pub const MAX_ARRAY_COUNT: u32 = 256;

/// Parameters of the array modifier. Copy `i` is moved by
/// `i * (relative * size_of_the_mesh + constant)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArrayParams {
    /// Number of copies, the original included (`1..=`[`MAX_ARRAY_COUNT`]).
    pub count: u32,
    /// Offset as a multiple of the mesh's bounding-box size (1 = copies touch).
    pub relative: DVec3,
    /// Offset in local units, added to the relative one.
    pub constant: DVec3,
}

impl Default for ArrayParams {
    fn default() -> Self {
        Self {
            count: 2,
            relative: DVec3::X,
            constant: DVec3::ZERO,
        }
    }
}

impl ArrayParams {
    pub(super) fn check(&self) -> Result<(), MeshError> {
        if !(1..=MAX_ARRAY_COUNT).contains(&self.count) {
            return Err(MeshError::InvalidParameter {
                name: "count",
                reason: "must be between 1 and 256",
            });
        }
        check_vec(self.relative, "relative")?;
        check_vec(self.constant, "constant")
    }
}

pub(super) fn array(mesh: &HalfEdgeMesh, p: &ArrayParams) -> Result<ModifiedMesh, MeshError> {
    p.check()?;
    let copies = p.count as usize;
    if mesh.face_count().saturating_mul(copies) > MAX_MODIFIED_FACES {
        return Err(MeshError::TooLarge);
    }
    let size = mesh.bounds().map_or(DVec3::ZERO, |(lo, hi)| hi - lo);
    let step = p.relative * size + p.constant;
    if !step.is_finite() {
        return Err(MeshError::InvalidParameter {
            name: "relative",
            reason: "the offset is too large",
        });
    }
    let (positions, faces) = mesh.to_polygons();
    let n = positions.len() as u32;
    let mut out_positions = Vec::with_capacity(positions.len() * copies);
    let mut polygons = Vec::with_capacity(faces.len() * copies);
    let mut source_faces = Vec::with_capacity(faces.len() * copies);
    for i in 0..copies {
        let shift = step * i as f64;
        out_positions.extend(positions.iter().map(|&pos| pos + shift));
        let base = n * i as u32;
        for (index, face) in faces.iter().enumerate() {
            polygons.push(face.iter().map(|&v| v + base).collect::<Vec<_>>());
            source_faces.push(index as u32);
        }
    }
    let result = HalfEdgeMesh::from_polygons(&out_positions, &polygons)?;
    result.validate()?;
    Ok(ModifiedMesh {
        mesh: result,
        source_faces,
    })
}
