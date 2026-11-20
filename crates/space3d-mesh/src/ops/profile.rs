//! Cross-section of a bevel: the curve between the two sides of a bevelled edge.
//!
//! Every end of a bevelled edge has two corner points, one on each neighbouring face, and the
//! original vertex `pivot` where the tangents of both faces meet. The profile is a rational
//! quadratic curve through the corners with `pivot` as control point: a circular arc for equal
//! arms, blended towards the straight chamfer by the `profile` parameter.

use std::collections::BTreeMap;

use glam::DVec3;

use crate::error::MeshError;
use crate::problem::{Param, ParamProblem};

/// Largest number of segments a bevel accepts.
pub const MAX_BEVEL_SEGMENTS: u32 = 32;

/// How a bevel is cut: the number of strips across the edge and how round they are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BevelShape {
    /// Strips across each bevelled edge, `1..=`[`MAX_BEVEL_SEGMENTS`]; `1` is a flat chamfer.
    pub segments: u32,
    /// `0.0` keeps the strips on the straight chamfer, `1.0` follows a circular arc.
    pub profile: f64,
}

impl Default for BevelShape {
    fn default() -> Self {
        Self {
            segments: 1,
            profile: 1.0,
        }
    }
}

impl BevelShape {
    /// Rejects a shape outside the supported ranges.
    pub(super) fn check(self) -> Result<(), MeshError> {
        if !(1..=MAX_BEVEL_SEGMENTS).contains(&self.segments) {
            return Err(MeshError::InvalidParameter {
                param: Param::Segments,
                problem: ParamProblem::OutOfRange { min: 1, max: 32 },
            });
        }
        if !(0.0..=1.0).contains(&self.profile) {
            return Err(MeshError::InvalidParameter {
                param: Param::Profile,
                problem: ParamProblem::OutOfRange { min: 0, max: 1 },
            });
        }
        Ok(())
    }
}

/// The `segments - 1` points strictly between `a` and `b`, in order from `a` to `b`.
pub(super) fn profile_points(a: DVec3, b: DVec3, pivot: DVec3, shape: BevelShape) -> Vec<DVec3> {
    let n = shape.segments.max(1);
    let (da, db) = (pivot - a, b - pivot);
    let (la, lb) = (da.length(), db.length());
    // Weight of a circular arc turning by the angle between the two tangents.
    let weight = if la < 1e-12 || lb < 1e-12 {
        1.0
    } else {
        ((1.0 + da.dot(db) / (la * lb)).clamp(0.0, 2.0) / 2.0).sqrt()
    };
    (1..n)
        .map(|k| {
            let t = f64::from(k) / f64::from(n);
            let (s, cross) = ((1.0 - t) * (1.0 - t), 2.0 * weight * t * (1.0 - t));
            let curve = (a * s + pivot * cross + b * (t * t)) / (s + cross + t * t);
            a.lerp(b, t).lerp(curve, shape.profile)
        })
        .collect()
}

/// Interior profile points, shared by everything that touches the same end of a bevel (the strip,
/// its neighbours at a corner, the cap) so that they weld.
pub(super) struct Rails {
    shape: BevelShape,
    cache: BTreeMap<(u32, u32, u32), Vec<u32>>,
}

impl Rails {
    pub fn new(shape: BevelShape) -> Self {
        Self {
            shape,
            cache: BTreeMap::new(),
        }
    }

    /// Number of segments of the bevel.
    pub fn segments(&self) -> u32 {
        self.shape.segments
    }

    /// Whether the bevel has several segments.
    pub fn is_multi(&self) -> bool {
        self.shape.segments > 1
    }

    /// Whether the cap of a corner needs a pole: several segments and some roundness.
    pub fn is_round(&self) -> bool {
        self.is_multi() && self.shape.profile > 0.0
    }

    /// The roundness of the profile.
    pub fn profile(&self) -> f64 {
        self.shape.profile
    }

    /// Vertex ids of the points between the corners `a` and `b` at original vertex `vertex`
    /// (`pivot` is its position), created on first use; reversed when `a > b`.
    pub fn between(
        &mut self,
        positions: &mut Vec<DVec3>,
        vertex: u32,
        pivot: DVec3,
        a: u32,
        b: u32,
    ) -> Vec<u32> {
        if a == b || !self.is_multi() {
            return Vec::new();
        }
        let (lo, hi) = (a.min(b), a.max(b));
        let shape = self.shape;
        let ids = self.cache.entry((vertex, lo, hi)).or_insert_with(|| {
            let points =
                profile_points(positions[lo as usize], positions[hi as usize], pivot, shape);
            points
                .into_iter()
                .map(|p| {
                    positions.push(p);
                    positions.len() as u32 - 1
                })
                .collect()
        });
        let mut out = ids.clone();
        if a > b {
            out.reverse();
        }
        out
    }
}
