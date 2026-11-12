//! GPU mesh data: vertex layout shared with `shaders/mesh_lit.wgsl`, upload helpers and the
//! per-object uniform block.

use std::sync::Arc;

use glam::{DMat3, DMat4, DVec3};
use space3d_mesh::FlatMesh;
use wgpu::{VertexAttribute, VertexBufferLayout, VertexFormat, VertexStepMode};

/// Identifies an uploaded mesh (chosen by the caller, e.g. one key per primitive kind).
pub type MeshKey = u64;

/// Bytes per vertex: position, flat normal, hull direction (3 x f32 each), face id (u32) and
/// triplanar UV (2 x f32).
pub const VERTEX_STRIDE: u64 = 48;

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
        VertexAttribute {
            format: VertexFormat::Float32x3,
            offset: 24,
            shader_location: 2,
        },
        VertexAttribute {
            format: VertexFormat::Uint32,
            offset: 36,
            shader_location: 3,
        },
        VertexAttribute {
            format: VertexFormat::Float32x2,
            offset: 40,
            shader_location: 4,
        },
    ],
};

/// Size in bytes of one [`object_bytes`] block: `mat4` + three `vec4` + two `vec4`.
pub const OBJECT_SIZE: u64 = (16 + 12 + 4 + 4) * 4;

/// One mesh instance to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawObject {
    /// Which uploaded mesh to draw.
    pub mesh: MeshKey,
    /// Local-to-world transform (f64; made camera-relative at draw time).
    pub world: DMat4,
    /// Draw the selection outline and tint.
    pub selected: bool,
    /// Face (index in the source mesh) to highlight, if any.
    pub face: Option<u32>,
    /// Palette index of the object's material (0 = the built-in default, `i` = the `i`-th of
    /// [`ViewportRenderer::set_materials`](crate::ViewportRenderer::set_materials), counted from 1).
    pub material: u32,
    /// Palette index of every face of the source mesh, for objects that paint faces differently
    /// (faces past the end use `material`). `None` = the whole object uses `material`.
    pub face_materials: Option<Arc<[u32]>>,
}

impl DrawObject {
    /// An unselected object with the default material.
    pub fn new(mesh: MeshKey, world: DMat4) -> Self {
        Self {
            mesh,
            world,
            selected: false,
            face: None,
            material: 0,
            face_materials: None,
        }
    }
}

/// Interleaved vertex bytes of a mesh.
pub fn vertex_bytes(mesh: &FlatMesh) -> Vec<u8> {
    let mut out = Vec::with_capacity(mesh.positions.len() * VERTEX_STRIDE as usize);
    for i in 0..mesh.positions.len() {
        for v in [mesh.positions[i], mesh.normals[i], mesh.hull_dirs[i]] {
            out.extend(f32_bytes(&v));
        }
        out.extend(mesh.face_ids[i].to_le_bytes());
        out.extend(f32_bytes(&mesh.uvs[i]));
    }
    out
}

/// Per-object uniforms: camera-relative model matrix, normal matrix (inverse transpose of the
/// linear part, one column per `vec4`), `(selected, face, open, 0)` and the integers
/// `(material, face table offset, face table length, 0)`.
pub fn object_bytes(
    object: &DrawObject,
    eye: DVec3,
    open_surface: bool,
    face_table: (u32, u32),
) -> Vec<u8> {
    let model = DMat4::from_translation(-eye) * object.world;
    let linear = DMat3::from_mat4(object.world);
    let normal = if linear.determinant().abs() > 1e-18 {
        linear.inverse().transpose()
    } else {
        DMat3::IDENTITY
    };
    let mut f: Vec<f32> = model.as_mat4().to_cols_array().to_vec();
    for col in [normal.x_axis, normal.y_axis, normal.z_axis] {
        f.extend([col.x as f32, col.y as f32, col.z as f32, 0.0]);
    }
    f.extend([
        if object.selected { 1.0 } else { 0.0 },
        object.face.map_or(-1.0, |face| face as f32),
        if open_surface { 1.0 } else { 0.0 },
        0.0,
    ]);
    let mut bytes = f32_bytes(&f);
    bytes.extend(u32_bytes(&[object.material, face_table.0, face_table.1, 0]));
    bytes
}

/// Little-endian bytes of `f32` values (GPU upload without `unsafe`).
pub fn f32_bytes(data: &[f32]) -> Vec<u8> {
    data.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// Little-endian bytes of `u32` values.
pub fn u32_bytes(data: &[u32]) -> Vec<u8> {
    data.iter().flat_map(|v| v.to_le_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use space3d_mesh::primitives;

    #[test]
    fn vertex_block_matches_the_declared_stride() {
        let flat = primitives::cube(2.0).unwrap().flat_mesh();
        assert_eq!(
            vertex_bytes(&flat).len() as u64,
            flat.positions.len() as u64 * VERTEX_STRIDE
        );
    }

    #[test]
    fn object_block_has_the_declared_size_and_is_camera_relative() {
        let object = DrawObject {
            selected: true,
            face: Some(4),
            material: 7,
            ..DrawObject::new(
                0,
                DMat4::from_translation(DVec3::new(1.0e9 + 3.0, 0.0, 0.0)),
            )
        };
        let bytes = object_bytes(&object, DVec3::new(1.0e9, 0.0, 0.0), false, (5, 9));
        assert_eq!(bytes.len() as u64, OBJECT_SIZE);
        let word = |i: usize| u32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!([word(32), word(33), word(34)], [7, 5, 9], "material slots");
        let float = |i: usize| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!(float(12), 3.0, "translation is relative to the eye");
        assert_eq!(float(28), 1.0, "selected flag");
        assert_eq!(float(29), 4.0, "highlighted face");
    }

    #[test]
    fn normal_matrix_stays_perpendicular_under_non_uniform_scale() {
        let object = DrawObject::new(0, DMat4::from_scale(DVec3::new(4.0, 1.0, 1.0)));
        let bytes = object_bytes(&object, DVec3::ZERO, false, (0, 0));
        let float = |i: usize| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!(float(16), 0.25, "x normal shrinks when x stretches");
    }
}
