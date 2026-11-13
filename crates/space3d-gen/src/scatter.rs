//! Scattering kitbash parts over the faces of a mesh (P3.2).
//!
//! [`scatter`] is a pure function of `(mesh, faces, parameters)`: the same inputs give the same
//! mesh on every OS. Each face draws from its own sub-stream, so what lands on face 3 does not
//! depend on which other faces were selected. The parts are added as separate shells after the
//! original faces, so **the indices of the original faces do not change** (per-face materials
//! and the face selection stay valid).

use std::ops::RangeInclusive;

use glam::{DMat4, DQuat, DVec3};
use space3d_mesh::{FaceId, HalfEdgeMesh};

use crate::generator::GenError;
use crate::greeble_parts::{GreebleStyle, build};
use crate::parts::MeshBuilder;
use crate::rng::GenRng;

/// Most parts one scatter may create (a guard against a typo turning into millions of faces).
pub const MAX_PARTS: usize = 10_000;

/// How many positions are tried for a part before it is given up.
const ATTEMPTS: usize = 16;

/// What to scatter and how densely.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScatterParams {
    /// Which parts to draw from.
    pub style: GreebleStyle,
    /// Average number of parts per unit of surface area.
    pub density: f64,
    /// Smallest part footprint (local units).
    pub min_size: f64,
    /// Largest part footprint (local units).
    pub max_size: f64,
    /// Seed of the random stream.
    pub seed: u64,
}

impl ScatterParams {
    /// Accepted densities.
    pub const DENSITY: RangeInclusive<f64> = 0.01..=100.0;
    /// Accepted part sizes.
    pub const SIZE: RangeInclusive<f64> = 0.005..=1000.0;

    /// Checks the numbers (finite, in range, `min_size <= max_size`).
    pub fn validate(&self) -> Result<(), GenError> {
        let bad = |what: &str| Err(GenError::Scatter(format!("{what} is out of range")));
        if !Self::DENSITY.contains(&self.density) {
            return bad("density");
        }
        if !Self::SIZE.contains(&self.min_size) || !Self::SIZE.contains(&self.max_size) {
            return bad("size");
        }
        if self.min_size > self.max_size {
            return Err(GenError::Scatter("min size exceeds max size".into()));
        }
        Ok(())
    }
}

impl Default for ScatterParams {
    fn default() -> Self {
        Self {
            style: GreebleStyle::Mixed,
            density: 4.0,
            min_size: 0.1,
            max_size: 0.3,
            seed: 1,
        }
    }
}

/// The result of a scatter.
#[derive(Debug, Clone)]
pub struct Scattered {
    /// The original mesh plus the parts.
    pub mesh: HalfEdgeMesh,
    /// How many parts were placed (can be fewer than asked when faces are too small or crowded).
    pub parts: usize,
}

/// Adds parts on `faces` of `mesh`. An empty face list is an error (nothing to do).
pub fn scatter(
    mesh: &HalfEdgeMesh,
    faces: &[usize],
    params: &ScatterParams,
) -> Result<Scattered, GenError> {
    params.validate()?;
    let mut faces = faces.to_vec();
    faces.sort_unstable();
    faces.dedup();
    if faces.is_empty() {
        return Err(GenError::Scatter("no face to scatter on".into()));
    }
    if let Some(&bad) = faces.iter().find(|&&f| f >= mesh.face_count()) {
        return Err(GenError::Scatter(format!("face {bad} does not exist")));
    }
    let expected: f64 = faces
        .iter()
        .map(|&f| mesh.face_area(FaceId::from_index(f)) * params.density)
        .sum();
    if expected > MAX_PARTS as f64 {
        return Err(GenError::TooManyParts {
            count: expected as usize,
            max: MAX_PARTS,
        });
    }
    let rng = GenRng::new(params.seed);
    let mut builder = MeshBuilder::new();
    builder.push(mesh, DMat4::IDENTITY);
    let mut parts = 0;
    for face in faces {
        parts += scatter_face(mesh, face, params, &rng, &mut builder)?;
    }
    Ok(Scattered {
        mesh: builder.build()?,
        parts,
    })
}

/// A planar view of a face: its outline and the basis of its plane.
struct Surface {
    origin: DVec3,
    normal: DVec3,
    u: DVec3,
    v: DVec3,
    outline: Vec<DVec3>,
}

impl Surface {
    fn of(mesh: &HalfEdgeMesh, face: FaceId) -> Option<Self> {
        let normal = mesh.face_normal(face);
        if normal == DVec3::ZERO {
            return None;
        }
        let helper = if normal.x.abs() < 0.9 {
            DVec3::X
        } else {
            DVec3::Y
        };
        let u = normal.cross(helper).normalize();
        Some(Self {
            origin: mesh.face_centroid(face),
            normal,
            u,
            v: normal.cross(u),
            outline: mesh
                .face_vertices(face)
                .into_iter()
                .map(|v| mesh.position(v))
                .collect(),
        })
    }

    fn plane(&self, p: DVec3) -> (f64, f64) {
        let d = p - self.origin;
        (d.dot(self.u), d.dot(self.v))
    }

    /// Is the disc of `radius` around `p` inside the outline (no edge closer than `radius`)?
    fn holds_disc(&self, p: DVec3, radius: f64) -> bool {
        let c = self.plane(p);
        let n = self.outline.len();
        let (mut inside, mut j) = (false, n - 1);
        for i in 0..n {
            let (a, b) = (self.plane(self.outline[j]), self.plane(self.outline[i]));
            if (a.1 > c.1) != (b.1 > c.1) && c.0 < (b.0 - a.0) * (c.1 - a.1) / (b.1 - a.1) + a.0 {
                inside = !inside;
            }
            if distance_to_segment(c, a, b) < radius {
                return false;
            }
            j = i;
        }
        inside
    }

    /// A point of the surface, uniform by area (fan triangulation of the outline).
    fn sample(&self, rng: &mut GenRng) -> DVec3 {
        let o = &self.outline;
        let areas: Vec<f64> = (1..o.len() - 1)
            .map(|i| (o[i] - o[0]).cross(o[i + 1] - o[0]).length())
            .collect();
        let mut pick = rng.unit() * areas.iter().sum::<f64>();
        let mut tri = areas.len() - 1;
        for (i, a) in areas.iter().enumerate() {
            if pick < *a {
                tri = i;
                break;
            }
            pick -= a;
        }
        let (r1, r2) = (rng.unit().sqrt(), rng.unit());
        o[0] * (1.0 - r1) + o[tri + 1] * (r1 * (1.0 - r2)) + o[tri + 2] * (r1 * r2)
    }
}

fn distance_to_segment(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (ab, ap) = ((b.0 - a.0, b.1 - a.1), (p.0 - a.0, p.1 - a.1));
    let len2 = ab.0 * ab.0 + ab.1 * ab.1;
    let t = if len2 > 0.0 {
        ((ap.0 * ab.0 + ap.1 * ab.1) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.0 - (a.0 + ab.0 * t)).hypot(p.1 - (a.1 + ab.1 * t))
}

/// Places the parts of one face; returns how many were placed.
fn scatter_face(
    mesh: &HalfEdgeMesh,
    face: usize,
    params: &ScatterParams,
    rng: &GenRng,
    builder: &mut MeshBuilder,
) -> Result<usize, GenError> {
    let id = FaceId::from_index(face);
    let Some(surface) = Surface::of(mesh, id) else {
        return Ok(0);
    };
    let rng = rng.fork("face", face as u64);
    let expected = mesh.face_area(id) * params.density;
    let count = expected.floor() as u64 + u64::from(rng.fork("count", 0).chance(expected.fract()));
    let tilt = DQuat::from_rotation_arc(DVec3::Y, surface.normal);
    let mut placed: Vec<(DVec3, f64)> = Vec::new();
    for i in 0..count {
        let mut r = rng.fork("part", i);
        let size = r.range(params.min_size, params.max_size);
        let kind = params.style.pick(&mut r);
        let part = build(kind, size, &mut r)?;
        for _ in 0..ATTEMPTS {
            let at = surface.sample(&mut r);
            let yaw = r.range(0.0, std::f64::consts::TAU);
            let free = placed
                .iter()
                .all(|&(p, pr)| p.distance(at) >= pr + part.radius);
            if free && surface.holds_disc(at, part.radius) {
                // Sunk a little into the surface so the part never floats on a curved face.
                let to = at - surface.normal * (size * 0.02);
                let turn = tilt * DQuat::from_rotation_y(yaw);
                builder.push(&part.mesh, DMat4::from_rotation_translation(turn, to));
                placed.push((at, part.radius));
                break;
            }
        }
    }
    Ok(placed.len())
}

#[cfg(test)]
mod tests;
