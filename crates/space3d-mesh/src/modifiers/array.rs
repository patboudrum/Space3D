//! Array modifier: copies of the mesh placed along a repeated offset.

use glam::{DQuat, DVec3};

use super::weld::{weld_faces, weld_map};
use super::{Axis, MAX_MODIFIED_FACES, ModifiedMesh, check_vec};
use crate::error::MeshError;
use crate::halfedge::HalfEdgeMesh;
use crate::ops::finish;
use crate::problem::{Param, ParamProblem, UnsupportedCase};

/// Largest number of copies.
pub const MAX_ARRAY_COUNT: u32 = 256;

/// Largest turn per copy, in degrees (either way).
pub const MAX_ARRAY_ANGLE: f64 = 360.0;

/// Parameters of the array modifier. Copy `i` is turned by `i * angle` degrees around the line
/// through `pivot` along `axis`, then moved by `i * (relative * size_of_the_mesh + constant)`.
/// With no offset and `angle = 360 / count` the copies form a radial array (a ring).
///
/// With `merge`, vertices of different copies closer than `merge_distance` are welded and the
/// walls between touching copies removed, so copies that touch (end to end, or the last one
/// closing a ring on the first) become one solid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArrayParams {
    /// Number of copies, the original included (`1..=`[`MAX_ARRAY_COUNT`]).
    pub count: u32,
    /// Offset as a multiple of the mesh's bounding-box size (1 = copies touch).
    pub relative: DVec3,
    /// Offset in local units, added to the relative one.
    pub constant: DVec3,
    /// Axis (of the local space) each copy is turned around.
    pub rotation_axis: Axis,
    /// Turn between two consecutive copies, in degrees (`-360..=360`; 0 = no rotation).
    pub angle: f64,
    /// A point of the rotation axis, in local units.
    pub pivot: DVec3,
    /// Weld the copies together where they touch.
    pub merge: bool,
    /// Welding distance, in local units.
    pub merge_distance: f64,
}

impl Default for ArrayParams {
    fn default() -> Self {
        Self {
            count: 2,
            relative: DVec3::X,
            constant: DVec3::ZERO,
            rotation_axis: Axis::Z,
            angle: 0.0,
            pivot: DVec3::ZERO,
            merge: false,
            merge_distance: 0.001,
        }
    }
}

impl ArrayParams {
    pub(super) fn check(&self) -> Result<(), MeshError> {
        if !(1..=MAX_ARRAY_COUNT).contains(&self.count) {
            return Err(MeshError::InvalidParameter {
                param: Param::Count,
                problem: ParamProblem::OutOfRange { min: 1, max: 256 },
            });
        }
        check_vec(self.relative, Param::Relative)?;
        check_vec(self.constant, Param::Constant)?;
        check_vec(self.pivot, Param::Pivot)?;
        if !self.merge_distance.is_finite() || self.merge_distance < 0.0 {
            return Err(MeshError::InvalidParameter {
                param: Param::MergeDistance,
                problem: ParamProblem::Negative,
            });
        }
        if !self.angle.is_finite() || self.angle.abs() > MAX_ARRAY_ANGLE {
            return Err(MeshError::InvalidParameter {
                param: Param::Angle,
                problem: ParamProblem::OutOfRange {
                    min: -360,
                    max: 360,
                },
            });
        }
        Ok(())
    }

    /// Rotation of copy `i` (exact power of the one-step turn, no drift from composing).
    fn turn(&self, i: usize) -> DQuat {
        DQuat::from_axis_angle(
            self.rotation_axis.unit(),
            (self.angle * i as f64).to_radians(),
        )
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
            param: Param::Relative,
            problem: ParamProblem::OffsetTooLarge,
        });
    }
    let (positions, faces) = mesh.to_polygons();
    let n = positions.len() as u32;
    let mut out_positions = Vec::with_capacity(positions.len() * copies);
    let mut polygons = Vec::with_capacity(faces.len() * copies);
    let mut source_faces = Vec::with_capacity(faces.len() * copies);
    for i in 0..copies {
        let shift = step * i as f64;
        let turn = p.turn(i);
        out_positions.extend(
            positions
                .iter()
                .map(|&pos| p.pivot + turn * (pos - p.pivot) + shift),
        );
        let base = n * i as u32;
        for (index, face) in faces.iter().enumerate() {
            polygons.push(face.iter().map(|&v| v + base).collect::<Vec<_>>());
            source_faces.push(index as u32);
        }
    }
    if p.merge && copies > 1 {
        let weld = weld_map(&out_positions, positions.len(), p.merge_distance);
        let (welded, from) = weld_faces(&polygons, &weld);
        if welded.is_empty() {
            return Err(MeshError::Unsupported {
                case: UnsupportedCase::ArrayEmpty,
            });
        }
        source_faces = from.into_iter().map(|i| source_faces[i]).collect();
        polygons = welded;
        let result = finish(out_positions, &polygons)?;
        result.validate()?;
        return Ok(ModifiedMesh {
            mesh: result,
            source_faces,
        });
    }
    let result = HalfEdgeMesh::from_polygons(&out_positions, &polygons)?;
    result.validate()?;
    Ok(ModifiedMesh {
        mesh: result,
        source_faces,
    })
}
