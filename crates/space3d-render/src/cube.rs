//! Unit-cube test geometry (24 vertices with flat normals) until real scene meshes exist.

use wgpu::{VertexAttribute, VertexBufferLayout, VertexFormat, VertexStepMode};

/// Bytes per vertex: position (3 x f32) + normal (3 x f32).
pub const VERTEX_STRIDE: u64 = 24;

/// Vertex layout matching `shaders/mesh_lit.wgsl`.
pub const VERTEX_LAYOUT: VertexBufferLayout<'static> = VertexBufferLayout {
    array_stride: VERTEX_STRIDE,
    step_mode: VertexStepMode::Vertex,
    attributes: &[
        VertexAttribute {
            format: VertexFormat::Float32x3,
            offset: 0,
            shader_location: 0,
        },
        VertexAttribute {
            format: VertexFormat::Float32x3,
            offset: 12,
            shader_location: 1,
        },
    ],
};

/// `(normal, u, v)` per face with `u x v = normal`, so corners `-u-v, u-v, u+v, -u+v` are CCW
/// when seen from outside.
const FACES: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
    ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
    ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
    ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
    ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
    ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
];

/// Vertex data (positions in `[-1, 1]`) and triangle indices of the cube.
pub fn geometry() -> (Vec<f32>, Vec<u16>) {
    let mut vertices = Vec::with_capacity(24 * 6);
    let mut indices = Vec::with_capacity(36);
    for (face, (n, u, v)) in FACES.into_iter().enumerate() {
        for (su, sv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            for axis in 0..3 {
                vertices.push(n[axis] + su * u[axis] + sv * v[axis]);
            }
            vertices.extend_from_slice(&n);
        }
        let base = u16::try_from(face * 4).expect("24 vertices fit in u16");
        indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }
    (vertices, indices)
}

/// Little-endian bytes of `f32` values (GPU upload without `unsafe`).
pub fn f32_bytes(data: &[f32]) -> Vec<u8> {
    data.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// Little-endian bytes of `u16` values.
pub fn u16_bytes(data: &[u16]) -> Vec<u8> {
    data.iter().flat_map(|v| v.to_le_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triangles_wind_counter_clockwise_outward() {
        let (vertices, indices) = geometry();
        let pos = |i: u16| {
            let o = usize::from(i) * 6;
            glam::Vec3::new(vertices[o], vertices[o + 1], vertices[o + 2])
        };
        assert_eq!(indices.len(), 36);
        for tri in indices.chunks(3) {
            let (a, b, c) = (pos(tri[0]), pos(tri[1]), pos(tri[2]));
            let normal = (b - a).cross(c - a).normalize();
            let center = (a + b + c) / 3.0;
            assert!(normal.dot(center) > 0.9, "triangle faces inward: {tri:?}");
        }
    }
}
