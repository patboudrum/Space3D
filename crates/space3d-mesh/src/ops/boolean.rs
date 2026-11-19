//! Boolean operators (union, difference, intersection) between two closed meshes.
//!
//! The intersection itself is computed by the `manifold-rust` crate (ADR-0013); this module
//! converts to and from its triangle meshes, turns every failure into a [`MeshError`] and merges
//! the coplanar triangles of the result back into convex polygons, so faces stay selectable as
//! faces and the fan triangulation used everywhere else stays exact.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

use glam::{DMat4, DVec3};
use manifold_rust::manifold::Manifold;
use manifold_rust::types::{BooleanEngine, Error, MeshGL64, OpType};

use super::boolean_control::BooleanControl;
use super::finish;
use crate::error::MeshError;
use crate::halfedge::HalfEdgeMesh;

/// Most triangles the two operands of a [`boolean`] may have together.
pub const MAX_BOOLEAN_TRIANGLES: usize = 2_000_000;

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

    // Prefer polygons; fall back on the raw triangles if the merge ever produces something the
    // half-edge mesh refuses.
    let merged = merge_coplanar(&positions, &triangles);
    let mesh = match finish(positions.clone(), &merged) {
        Ok(mesh) if mesh.is_closed() => mesh,
        _ => finish(positions, &triangles)?,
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

/// Area vector (normal × twice the area) of a polygon, by Newell's method.
fn area_vector(positions: &[DVec3], face: &[u32]) -> DVec3 {
    let p = |i: usize| positions[face[i % face.len()] as usize];
    (0..face.len()).map(|i| p(i).cross(p(i + 1))).sum()
}

/// Greedily merges triangles that share an edge and a plane into larger **convex** polygons.
/// Vertices are never removed, so the surface and its connectivity are unchanged.
fn merge_coplanar(positions: &[DVec3], triangles: &[Vec<u32>]) -> Vec<Vec<u32>> {
    let mut faces: Vec<Option<Vec<u32>>> = triangles.iter().cloned().map(Some).collect();
    let mut owner: HashMap<(u32, u32), usize> = HashMap::new();
    for (f, tri) in triangles.iter().enumerate() {
        for i in 0..3 {
            owner.insert((tri[i], tri[(i + 1) % 3]), f);
        }
    }
    for seed in 0..faces.len() {
        let Some(start) = faces[seed].clone() else {
            continue;
        };
        // The plane of the seed triangle stays the reference while the polygon grows.
        let normal = area_vector(positions, &start).normalize_or_zero();
        if normal == DVec3::ZERO {
            continue;
        }
        let origin = positions[start[0] as usize];
        let mut poly = start;
        let mut edge = 0;
        while edge < poly.len() {
            let (u, v) = (poly[edge], poly[(edge + 1) % poly.len()]);
            let grown = owner
                .get(&(v, u))
                .copied()
                .filter(|&other| other != seed)
                .and_then(|other| {
                    let candidate = faces[other].as_ref()?;
                    join(positions, &poly, edge, candidate, normal, origin).map(|p| (other, p))
                });
            match grown {
                Some((other, joined)) => {
                    for i in 0..joined.len() {
                        owner.insert((joined[i], joined[(i + 1) % joined.len()]), seed);
                    }
                    faces[other] = None;
                    poly = joined;
                    edge = 0;
                }
                None => edge += 1,
            }
        }
        faces[seed] = Some(poly);
    }
    faces.into_iter().flatten().collect()
}

/// `poly` and `other` joined across edge `edge` of `poly`, if `other` lies in the plane
/// (`normal`, `origin`), shares only that edge with `poly`, and the union is convex.
fn join(
    positions: &[DVec3],
    poly: &[u32],
    edge: usize,
    other: &[u32],
    normal: DVec3,
    origin: DVec3,
) -> Option<Vec<u32>> {
    let (u, v) = (poly[edge], poly[(edge + 1) % poly.len()]);
    let at = other.iter().position(|&x| x == u)?;
    // `other` runs v -> u, so its vertices after u, up to v excluded, are the new ones.
    let extra: Vec<u32> = (1..other.len() - 1)
        .map(|i| other[(at + i) % other.len()])
        .collect();
    let scale = poly
        .iter()
        .chain(&extra)
        .map(|&i| (positions[i as usize] - origin).length())
        .fold(0.0, f64::max);
    let flat = |&i: &u32| (positions[i as usize] - origin).dot(normal).abs() <= 1e-9 * scale;
    if !extra.iter().all(flat) || area_vector(positions, other).dot(normal) <= 0.0 {
        return None;
    }
    // Sharing more than this edge would repeat a vertex in the joined polygon.
    if extra.iter().any(|x| poly.contains(x)) {
        return None;
    }
    // v, the rest of `poly` back to u, then the new vertices.
    let n = poly.len();
    let mut joined: Vec<u32> = (0..n).map(|i| poly[(edge + 1 + i) % n]).collect();
    debug_assert_eq!((joined[0], joined[n - 1]), (v, u));
    joined.extend(extra);
    let m = joined.len();
    let p = |i: usize| positions[joined[i % m] as usize];
    let convex = (0..m).all(|i| {
        let (e1, e2) = (p(i + 1) - p(i), p(i + 2) - p(i + 1));
        e1.cross(e2).dot(normal) >= -1e-9 * e1.length() * e2.length()
    });
    convex.then_some(joined)
}
