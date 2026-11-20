//! Mirror modifier: the mesh plus its reflection through a coordinate plane.

use glam::DVec3;

use super::clip::{ClipSide, clip};
use super::{MAX_MODIFIED_FACES, ModifiedMesh};
use crate::error::MeshError;
use crate::halfedge::HalfEdgeMesh;
use crate::ops::finish;
use crate::problem::{Param, ParamProblem, UnsupportedCase};

/// A coordinate axis of the mesh's local space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Axis {
    /// The X axis (mirror plane YZ).
    X,
    /// The Y axis (mirror plane XZ).
    Y,
    /// The Z axis (mirror plane XY).
    Z,
}

impl Axis {
    /// The three axes in order.
    pub const ALL: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

    fn index(self) -> usize {
        self as usize
    }

    /// The unit vector along this axis.
    pub fn unit(self) -> DVec3 {
        let mut v = DVec3::ZERO;
        v[self.index()] = 1.0;
        v
    }

    /// Stable lowercase name (project files).
    pub fn id(self) -> &'static str {
        ["x", "y", "z"][self.index()]
    }

    /// Reverse of [`Axis::id`].
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.id() == id)
    }
}

/// Shortest accepted free normal: below it the direction is lost in rounding.
const MIN_NORMAL_LENGTH: f64 = 1e-9;

/// Smallest distance from the plane at which a clip tells a vertex on the plane from one beside it
/// (below it, rounding noise would cut slivers).
const CLIP_MIN_TOLERANCE: f64 = 1e-9;

/// A live link from a mirror plane to another object: the plane goes through that object's origin,
/// perpendicular to one of its local axes, and follows it when it moves.
///
/// The mesh crate knows nothing about scenes: `object` is an opaque identifier that the caller
/// (the scene) resolves into `normal` and `offset` *before* evaluating. [`mirror`] itself ignores it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaneLink {
    /// Raw identifier of the object the plane follows.
    pub object: u64,
    /// The local axis of that object the plane is perpendicular to.
    pub axis: Axis,
}

/// Parameters of the mirror modifier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MirrorParams {
    /// The object the plane follows, if any. When the object is known, the scene overwrites
    /// `normal` and `offset` with its plane; they keep the last known plane otherwise.
    pub link: Option<PlaneLink>,
    /// The axis the mirror plane is perpendicular to.
    pub axis: Axis,
    /// A free plane normal (local space, any length): when set, the plane is no longer
    /// perpendicular to `axis` but to this direction, and `offset` is the distance along it.
    pub normal: Option<DVec3>,
    /// Where the plane cuts its normal, in local units (0 = through the local origin): the
    /// coordinate along `axis` (or along the unit `normal`) of the point the mesh is mirrored
    /// around.
    pub offset: f64,
    /// Weld vertices within `merge_distance` of the plane to their reflection, and remove the
    /// faces lying in the plane (they would be doubled inside the joined solid).
    pub merge: bool,
    /// Welding distance, in local units.
    pub merge_distance: f64,
    /// Cut the mesh at the plane before mirroring, keeping this side (ADR-0133): what lies on the
    /// other side is replaced by the reflection of the kept side.
    pub clip: ClipSide,
}

impl Default for MirrorParams {
    fn default() -> Self {
        Self {
            link: None,
            axis: Axis::X,
            normal: None,
            offset: 0.0,
            merge: true,
            merge_distance: 0.001,
            clip: ClipSide::Off,
        }
    }
}

impl MirrorParams {
    pub(super) fn check(&self) -> Result<(), MeshError> {
        if let Some(n) = self.normal
            && (!n.is_finite() || n.length() < MIN_NORMAL_LENGTH)
        {
            return Err(MeshError::InvalidParameter {
                param: Param::Normal,
                problem: ParamProblem::NoDirection,
            });
        }
        if !self.offset.is_finite() {
            return Err(MeshError::InvalidParameter {
                param: Param::Offset,
                problem: ParamProblem::NotFinite,
            });
        }
        if !self.merge_distance.is_finite() || self.merge_distance < 0.0 {
            return Err(MeshError::InvalidParameter {
                param: Param::MergeDistance,
                problem: ParamProblem::Negative,
            });
        }
        Ok(())
    }
}

pub(super) fn mirror(mesh: &HalfEdgeMesh, p: &MirrorParams) -> Result<ModifiedMesh, MeshError> {
    p.check()?;
    if mesh.face_count() * 2 > MAX_MODIFIED_FACES {
        return Err(MeshError::TooLarge);
    }
    let axis = p.axis.index();
    let normal = p.normal.map(DVec3::normalize);
    // Signed distance to the plane, and reflection. An axis-aligned plane keeps the exact
    // `2 * offset - x` form so older projects reproduce bit for bit.
    let distance = |pos: &DVec3| match normal {
        Some(n) => n.dot(*pos) - p.offset,
        None => pos[axis] - p.offset,
    };
    let reflect = |pos: &DVec3| match normal {
        Some(n) => *pos - 2.0 * (n.dot(*pos) - p.offset) * n,
        None => {
            let mut r = *pos;
            r[axis] = 2.0 * p.offset - r[axis];
            r
        }
    };
    let (positions, faces) = mesh.to_polygons();
    // Which input face each polygon comes from: the identity, unless the clip drops some.
    let (positions, faces, origin) = match p.clip {
        ClipSide::Off => {
            let origin = (0..faces.len() as u32).collect();
            (positions, faces, origin)
        }
        side => {
            let tolerance = if p.merge { p.merge_distance } else { 0.0 }.max(CLIP_MIN_TOLERANCE);
            let c = clip(&positions, &faces, distance, side, tolerance);
            (c.positions, c.faces, c.origin)
        }
    };
    let count = positions.len() as u32;

    // Reflection of every vertex: itself when welded, else a new vertex.
    let mut out = positions.clone();
    let mut twin = Vec::with_capacity(positions.len());
    let mut on_plane = Vec::with_capacity(positions.len());
    for (i, pos) in positions.iter().enumerate() {
        let welded = p.merge && distance(pos).abs() <= p.merge_distance;
        on_plane.push(welded);
        if welded {
            twin.push(i as u32);
        } else {
            twin.push(out.len() as u32);
            out.push(reflect(pos));
        }
    }
    debug_assert!(out.len() as u32 >= count);

    let mut polygons: Vec<Vec<u32>> = Vec::with_capacity(faces.len() * 2);
    let mut source_faces = Vec::with_capacity(faces.len() * 2);
    let mut mirrored: Vec<Vec<u32>> = Vec::new();
    let mut mirrored_source = Vec::new();
    for (index, face) in faces.iter().enumerate() {
        if face.iter().all(|&v| on_plane[v as usize]) {
            continue; // doubled by its own reflection: both copies disappear
        }
        polygons.push(face.clone());
        source_faces.push(origin[index]);
        // Reflection reverses the winding.
        mirrored.push(face.iter().rev().map(|&v| twin[v as usize]).collect());
        mirrored_source.push(origin[index]);
    }
    if polygons.is_empty() {
        return Err(MeshError::Unsupported {
            case: UnsupportedCase::MirrorEmpty,
        });
    }
    polygons.append(&mut mirrored);
    source_faces.append(&mut mirrored_source);

    let result = finish(out, &polygons)?;
    result.validate()?;
    Ok(ModifiedMesh {
        mesh: result,
        source_faces,
    })
}
