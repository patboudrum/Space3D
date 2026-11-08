//! Parametric primitives. All are Y-up, centred on the origin, counter-clockwise outward, and
//! fully deterministic: same parameters, same mesh.
//!
//! Angles go counter-clockwise seen from +Y: `x = r cos(t)`, `z = -r sin(t)`.

use std::f64::consts::TAU;

use glam::DVec3;

use crate::error::MeshError;
use crate::halfedge::HalfEdgeMesh;

/// Upper bound on any segment/ring count (keeps a typo from allocating gigabytes).
pub const MAX_SEGMENTS: u32 = 1024;

fn positive(name: &'static str, value: f64) -> Result<(), MeshError> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(MeshError::InvalidParameter {
            name,
            reason: "must be a finite number > 0",
        })
    }
}

fn count(name: &'static str, value: u32, min: u32) -> Result<(), MeshError> {
    if (min..=MAX_SEGMENTS).contains(&value) {
        Ok(())
    } else {
        Err(MeshError::InvalidParameter {
            name,
            reason: "outside the supported range",
        })
    }
}

/// Point on the horizontal circle of radius `r` at step `i` of `n`.
fn on_circle(r: f64, y: f64, i: u32, n: u32) -> DVec3 {
    let t = TAU * f64::from(i) / f64::from(n);
    DVec3::new(r * t.cos(), y, -r * t.sin())
}

/// Flat grid in the XZ plane facing +Y (open mesh, boundary = the border).
pub fn plane(
    width: f64,
    depth: f64,
    x_segments: u32,
    z_segments: u32,
) -> Result<HalfEdgeMesh, MeshError> {
    positive("width", width)?;
    positive("depth", depth)?;
    count("x_segments", x_segments, 1)?;
    count("z_segments", z_segments, 1)?;
    let mut positions = Vec::new();
    for i in 0..=x_segments {
        for j in 0..=z_segments {
            positions.push(DVec3::new(
                width * (f64::from(i) / f64::from(x_segments) - 0.5),
                0.0,
                depth * (f64::from(j) / f64::from(z_segments) - 0.5),
            ));
        }
    }
    let at = |i: u32, j: u32| i * (z_segments + 1) + j;
    let mut faces = Vec::new();
    for i in 0..x_segments {
        for j in 0..z_segments {
            faces.push(vec![at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)]);
        }
    }
    HalfEdgeMesh::from_polygons(&positions, &faces)
}

/// Box with the given edge lengths along X, Y, Z: 8 vertices, 6 quads.
pub fn cuboid(size: DVec3) -> Result<HalfEdgeMesh, MeshError> {
    positive("size.x", size.x)?;
    positive("size.y", size.y)?;
    positive("size.z", size.z)?;
    // Vertex index = x + 2y + 4z (each bit selects the max side).
    let positions: Vec<DVec3> = (0..8u32)
        .map(|i| {
            let bit = |b: u32| f64::from((i >> b) & 1) - 0.5;
            DVec3::new(bit(0), bit(1), bit(2)) * size
        })
        .collect();
    let faces = [
        [1, 3, 7, 5], // +X
        [0, 4, 6, 2], // -X
        [2, 6, 7, 3], // +Y
        [0, 1, 5, 4], // -Y
        [4, 5, 7, 6], // +Z
        [0, 2, 3, 1], // -Z
    ];
    HalfEdgeMesh::from_polygons(&positions, &faces)
}

/// Cube with edge length `size`.
pub fn cube(size: f64) -> Result<HalfEdgeMesh, MeshError> {
    cuboid(DVec3::splat(size))
}

/// Cylinder along Y with two n-gon caps.
pub fn cylinder(radius: f64, height: f64, segments: u32) -> Result<HalfEdgeMesh, MeshError> {
    positive("radius", radius)?;
    positive("height", height)?;
    count("segments", segments, 3)?;
    let n = segments;
    let mut positions = Vec::new();
    for y in [-0.5 * height, 0.5 * height] {
        positions.extend((0..n).map(|i| on_circle(radius, y, i, n)));
    }
    let mut faces = Vec::new();
    for i in 0..n {
        let j = (i + 1) % n;
        faces.push(vec![i, j, n + j, n + i]);
    }
    faces.push((n..2 * n).collect());
    faces.push((0..n).rev().collect());
    HalfEdgeMesh::from_polygons(&positions, &faces)
}

/// Cone along Y: n-gon base at `-height/2`, apex at `+height/2`.
pub fn cone(radius: f64, height: f64, segments: u32) -> Result<HalfEdgeMesh, MeshError> {
    positive("radius", radius)?;
    positive("height", height)?;
    count("segments", segments, 3)?;
    let n = segments;
    let mut positions: Vec<DVec3> = (0..n)
        .map(|i| on_circle(radius, -0.5 * height, i, n))
        .collect();
    positions.push(DVec3::new(0.0, 0.5 * height, 0.0));
    let mut faces: Vec<Vec<u32>> = (0..n).map(|i| vec![i, (i + 1) % n, n]).collect();
    faces.push((0..n).rev().collect());
    HalfEdgeMesh::from_polygons(&positions, &faces)
}

/// Sphere with pole triangles and `rings - 2` bands of quads between them.
pub fn uv_sphere(radius: f64, segments: u32, rings: u32) -> Result<HalfEdgeMesh, MeshError> {
    positive("radius", radius)?;
    count("segments", segments, 3)?;
    count("rings", rings, 2)?;
    let n = segments;
    let mut positions = vec![DVec3::new(0.0, radius, 0.0)];
    for k in 1..rings {
        let polar = std::f64::consts::PI * f64::from(k) / f64::from(rings);
        positions
            .extend((0..n).map(|i| on_circle(radius * polar.sin(), radius * polar.cos(), i, n)));
    }
    positions.push(DVec3::new(0.0, -radius, 0.0));
    let south = u32::try_from(positions.len() - 1).map_err(|_| MeshError::TooLarge)?;
    let ring = |k: u32, i: u32| 1 + (k - 1) * n + i % n;

    let mut faces = Vec::new();
    for i in 0..n {
        faces.push(vec![0, ring(1, i), ring(1, i + 1)]);
    }
    for k in 1..rings - 1 {
        for i in 0..n {
            faces.push(vec![
                ring(k, i),
                ring(k + 1, i),
                ring(k + 1, i + 1),
                ring(k, i + 1),
            ]);
        }
    }
    for i in 0..n {
        faces.push(vec![south, ring(rings - 1, i + 1), ring(rings - 1, i)]);
    }
    HalfEdgeMesh::from_polygons(&positions, &faces)
}

/// Torus around the Y axis. `major_radius` (axis to tube centre) must exceed `minor_radius`.
pub fn torus(
    major_radius: f64,
    minor_radius: f64,
    major_segments: u32,
    minor_segments: u32,
) -> Result<HalfEdgeMesh, MeshError> {
    positive("major_radius", major_radius)?;
    positive("minor_radius", minor_radius)?;
    if minor_radius >= major_radius {
        return Err(MeshError::InvalidParameter {
            name: "minor_radius",
            reason: "must be smaller than major_radius",
        });
    }
    count("major_segments", major_segments, 3)?;
    count("minor_segments", minor_segments, 3)?;
    let (nu, nv) = (major_segments, minor_segments);
    let mut positions = Vec::new();
    for i in 0..nu {
        for j in 0..nv {
            let phi = TAU * f64::from(j) / f64::from(nv);
            positions.push(on_circle(
                major_radius + minor_radius * phi.cos(),
                minor_radius * phi.sin(),
                i,
                nu,
            ));
        }
    }
    let at = |i: u32, j: u32| (i % nu) * nv + j % nv;
    let mut faces = Vec::new();
    for i in 0..nu {
        for j in 0..nv {
            faces.push(vec![at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
        }
    }
    HalfEdgeMesh::from_polygons(&positions, &faces)
}
