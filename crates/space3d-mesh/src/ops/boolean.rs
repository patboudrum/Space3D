//! Boolean operators (union, difference, intersection) between two closed meshes.
//!
//! The intersection itself is computed by the `manifold-rust` crate (ADR-0013); this module
//! converts to and from its triangle meshes, turns every failure into a [`MeshError`] and merges
//! the coplanar triangles of the result back into convex polygons (see `merge`, ADR-0149), so
//! faces stay selectable as faces and the fan triangulation used everywhere else stays exact.

use std::panic::{AssertUnwindSafe, catch_unwind};

use glam::{DMat4, DVec3};
use manifold_rust::manifold::Manifold;
use manifold_rust::types::{BooleanEngine, Error, MeshGL64, OpType};

use super::boolean_control::BooleanControl;
use super::finish;
use super::merge::{merge_coplanar, merge_faces};
use crate::error::MeshError;
use crate::halfedge::HalfEdgeMesh;

/// Most triangles the two operands of a [`boolean`] may have together.
pub const MAX_BOOLEAN_TRIANGLES: usize = 2_000_000;

/// A way of regrouping triangles (positions, triangles) into polygons.
type Merge = fn(&[DVec3], &[Vec<u32>]) -> Vec<Vec<u32>>;

/// Which boolean [`boolean`] computes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BooleanOp {
    /// Everything inside `a` or `b`.
    Union,
    /// What is inside `a` but not inside `b`.
    Difference,
    /// What is inside both `a` and `b`.
    Intersection,
}

impl BooleanOp {
    /// Every operation, in display order.
    pub const ALL: [Self; 3] = [Self::Union, Self::Difference, Self::Intersection];
}

fn unsupported(reason: &'static str) -> MeshError {
    MeshError::Unsupported { reason }
}

/// Computes `a op b`, with `b` first moved by `b_to_a` into the space of `a`.
///
/// Both meshes must be closed. The result is a closed, validated mesh in the space of `a`; it may
/// have several components (disjoint union, cavity). An empty result (e.g. `a - a`) is an error,
/// as are non-finite or singular transforms and oversized inputs. Deterministic.
pub fn boolean(
    a: &HalfEdgeMesh,
    b: &HalfEdgeMesh,
    b_to_a: DMat4,
    op: BooleanOp,
) -> Result<HalfEdgeMesh, MeshError> {
    boolean_with_control(a, b, b_to_a, op, None)
}

/// [`boolean`] that can be stopped and watched from another thread through `control`.
///
/// Cancelling returns [`MeshError::Cancelled`] and builds nothing. With `None` this is exactly
/// [`boolean`].
pub fn boolean_with_control(
    a: &HalfEdgeMesh,
    b: &HalfEdgeMesh,
    b_to_a: DMat4,
    op: BooleanOp,
    control: Option<&BooleanControl>,
) -> Result<HalfEdgeMesh, MeshError> {
    let cancelled = || control.is_some_and(BooleanControl::is_cancelled);
    let det = b_to_a.determinant();
    if !b_to_a.is_finite() || !det.is_finite() || det.abs() < 1e-300 {
        return Err(MeshError::InvalidParameter {
            name: "b_to_a",
            reason: "must be a finite, invertible transform",
        });
    }
    if !a.is_closed() || !b.is_closed() || a.face_count() == 0 || b.face_count() == 0 {
        return Err(unsupported(
            "booleans need two closed meshes (no open border)",
        ));
    }
    let (ta, tb) = (a.triangulate(), b.triangulate());
    if ta.len() + tb.len() > MAX_BOOLEAN_TRIANGLES {
        return Err(MeshError::TooLarge);
    }
    let soup = |mesh: &HalfEdgeMesh, tris: &[[crate::VertexId; 3]], m: Option<DMat4>| {
        let mut gl = MeshGL64 {
            num_prop: 3,
            ..MeshGL64::default()
        };
        for &p in mesh.positions() {
            let p = m.map_or(p, |m| m.transform_point3(p));
            gl.vert_properties.extend([p.x, p.y, p.z]);
        }
        // A mirroring transform turns the mesh inside out: flip the winding back.
        let flip = m.is_some() && det < 0.0;
        for t in tris {
            let [i, j, k] = t.map(|v| v.index() as u64);
            gl.tri_verts
                .extend(if flip { [i, k, j] } else { [i, j, k] });
        }
        gl
    };
    let (ga, gb) = (soup(a, &ta, None), soup(b, &tb, Some(b_to_a)));
    if cancelled() {
        return Err(MeshError::Cancelled);
    }
    if let Some(control) = control {
        control.prepared();
    }
    let reporter = control.map(BooleanControl::reporter);

    // The library is not supposed to panic, but a crash of the editor is never acceptable.
    let computed = catch_unwind(AssertUnwindSafe(|| {
        let (ma, mb) = (Manifold::from_mesh_gl64(&ga), Manifold::from_mesh_gl64(&gb));
        check(ma.status())?;
        check(mb.status())?;
        // `Auto` switches to the exact-arithmetic engine when an operand intersects itself
        // (overlapping copies of an array modifier, a face dragged through another).
        let engine = BooleanEngine::Auto;
        let op = match op {
            BooleanOp::Union => OpType::Add,
            BooleanOp::Difference => OpType::Subtract,
            BooleanOp::Intersection => OpType::Intersect,
        };
        let token = control.map(BooleanControl::token);
        let out = ma.boolean_with_engine_and_progress(&mb, op, engine, token, reporter.as_ref());
        check(out.status())?;
        Ok(out.get_mesh_gl64(0))
    }))
    .map_err(|_| MeshError::Corrupt("the boolean engine failed on this geometry".into()))??;

    if cancelled() {
        return Err(MeshError::Cancelled);
    }
    if let Some(control) = control {
        control.engine_done();
    }
    let stride = computed.num_prop as usize;
    if computed.tri_verts.is_empty() || stride < 3 {
        return Err(unsupported("the result of the boolean is empty"));
    }
    let positions: Vec<DVec3> = computed
        .vert_properties
        .chunks_exact(stride)
        .map(|c| DVec3::new(c[0], c[1], c[2]))
        .collect();
    let mut triangles = Vec::with_capacity(computed.tri_verts.len() / 3);
    for t in computed.tri_verts.as_chunks::<3>().0 {
        let index = |v: u64| u32::try_from(v).map_err(|_| MeshError::TooLarge);
        triangles.push(vec![index(t[0])?, index(t[1])?, index(t[2])?]);
    }

    // Prefer polygons: whole coplanar regions first, the greedy merge next, the raw triangles if
    // the half-edge mesh refuses both.
    let merges: [Merge; 2] = [merge_faces, merge_coplanar];
    let merged = merges.iter().find_map(|merge| {
        let mesh = finish(positions.clone(), &merge(&positions, &triangles)).ok()?;
        mesh.is_closed().then_some(mesh)
    });
    let mesh = match merged {
        Some(mesh) => mesh,
        None => finish(positions, &triangles)?,
    };
    mesh.validate()?;
    if let Some(control) = control {
        control.set(1.0);
    }
    Ok(mesh)
}

fn check(status: Error) -> Result<(), MeshError> {
    match status {
        Error::NoError => Ok(()),
        Error::Cancelled => Err(MeshError::Cancelled),
        Error::NonFiniteVertex => Err(MeshError::InvalidParameter {
            name: "b_to_a",
            reason: "moves the mesh to a non-finite position",
        }),
        Error::ResultTooLarge => Err(MeshError::TooLarge),
        other => Err(MeshError::Corrupt(format!(
            "the boolean engine refused the mesh ({other:?})"
        ))),
    }
}
