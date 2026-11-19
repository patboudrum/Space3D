//! GPU mesh data: vertex layout shared with `shaders/mesh_lit.wgsl`, upload helpers and the
//! per-object uniform block.

use std::sync::Arc;

use crate::halo_light::Halo;
use glam::{DMat3, DMat4, DVec3};
use space3d_mesh::FlatMesh;
use space3d_spacekit::{PlanetParams, StarParams, atmosphere_shell};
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

/// Size in bytes of one [`object_bytes`] block: `mat4` + three `vec4` + two `vec4` + nine `vec4`
/// of planet data + the `vec4` of its light.
pub const OBJECT_SIZE: u64 = (16 + 12 + 4 + 4 + 36 + 4) * 4;

/// One mesh instance to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawObject {
    /// Which uploaded mesh to draw.
    pub mesh: MeshKey,
    /// Local-to-world transform (f64; made camera-relative at draw time).
    pub world: DMat4,
    /// Draw the selection outline and tint.
    pub selected: bool,
    /// Faces (indices in the source mesh) to highlight; empty = none.
    pub faces: Arc<[u32]>,
    /// Faces to highlight in a second, distinct tint (the mirror images of `faces` in modeling
    /// symmetry); empty = none. A face in both sets shows the first tint.
    pub mirror_faces: Arc<[u32]>,
    /// Palette index of the object's material (0 = the built-in default, `i` = the `i`-th of
    /// [`ViewportRenderer::set_materials`](crate::ViewportRenderer::set_materials), counted from 1).
    pub material: u32,
    /// Palette index of every face of the source mesh, for objects that paint faces differently
    /// (faces past the end use `material`). `None` = the whole object uses `material`.
    pub face_materials: Option<Arc<[u32]>>,
    /// Draw as a procedural planet of this kind instead of `mesh` (the node's scale is its
    /// radius). The renderer uses its own smooth sphere; `mesh` is ignored.
    pub planet: Option<PlanetParams>,
    /// Draw as a star (glowing sphere and lens flare) instead of `mesh`; the node's scale is
    /// its radius. Ignored if `planet` is set.
    pub star: Option<StarParams>,
    /// What the ID pass writes where this object is seen (its low 24 bits; 0 reads as "nothing").
    pub id: u32,
}

impl DrawObject {
    /// An unselected object with the default material.
    pub fn new(mesh: MeshKey, world: DMat4) -> Self {
        Self {
            mesh,
            world,
            selected: false,
            faces: Arc::from([]),
            mirror_faces: Arc::from([]),
            material: 0,
            face_materials: None,
            planet: None,
            star: None,
            id: 0,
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

/// The bit set of `faces` as the shader reads it from the face table: the number of words, then
/// the words (face `f` is bit `f % 32` of word `f / 32`). Empty for no faces.
pub fn highlight_words(faces: &[u32]) -> Vec<u32> {
    let Some(&max) = faces.iter().max() else {
        return Vec::new();
    };
    let count = max as usize / 32 + 1;
    let mut words = vec![0u32; count + 1];
    words[0] = count as u32;
    for &f in faces {
        words[1 + f as usize / 32] |= 1 << (f % 32);
    }
    words
}

/// The two bit sets of the highlighted faces as the shader reads them from the face table: the
/// bit set of `faces` (see [`highlight_words`]) followed by the one of `mirror`. Empty when both are.
pub fn highlight_table(faces: &[u32], mirror: &[u32]) -> Vec<u32> {
    if faces.is_empty() && mirror.is_empty() {
        return Vec::new();
    }
    let mut table = highlight_words(faces);
    if table.is_empty() {
        table.push(0);
    }
    table.extend(highlight_words(mirror));
    table
}

/// Per-object uniforms: camera-relative model matrix, normal matrix (inverse transpose of the
/// linear part, one column per `vec4`), `(selected, highlight, open, altitude)` and the integers
/// `(material, face table offset, face table length, id)`. `highlight` is the offset, in the face
/// table, of the bit sets of the highlighted faces (see [`highlight_table`]), `None` for no highlight.
pub fn object_bytes(
    object: &DrawObject,
    eye: DVec3,
    open_surface: bool,
    face_table: (u32, u32),
    highlight: Option<u32>,
) -> Vec<u8> {
    // A star stays round whatever its node's scale: its radius is the first column's length.
    let world = if object.star.is_some() {
        round(object.world)
    } else {
        object.world
    };
    let model = DMat4::from_translation(-eye) * world;
    let linear = DMat3::from_mat4(world);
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
        highlight.map_or(-1.0, |offset| offset as f32),
        if open_surface { 1.0 } else { 0.0 },
        eye_altitude(&world, eye),
    ]);
    let mut bytes = f32_bytes(&f);
    bytes.extend(u32_bytes(&[
        object.material,
        face_table.0,
        face_table.1,
        object.id,
    ]));
    let block = match (&object.planet, &object.star) {
        (Some(planet), _) => planet_block(Some(planet)),
        (None, Some(star)) => star_block(star),
        (None, None) => [0.0; 36],
    };
    bytes.extend(f32_bytes(&block));
    bytes.extend(f32_bytes(&[0.0; 4])); // the light, see `set_halo`
    bytes
}

/// Float index, in an [`object_bytes`] block, of the bit mask of the other bodies whose shadow may
/// reach this planet's halo, ground or ring (the free fourth slot of the atmosphere colour).
const CASTER_MASK: usize = 16 + 12 + 4 + 4 + 27;

/// Float index, in an [`object_bytes`] block, of the `vec4` holding the direction towards the
/// light that lights this planet and the tangent of its apparent radius.
const HALO_LIGHT: usize = 16 + 12 + 4 + 4 + 36;

/// Writes into an [`object_bytes`] block what a planet's light is (see `halo_light.rs`): the mask
/// of the bodies that shade it (`Casters::mask`; at most
/// [`MAX_CASTERS`](crate::casters::MAX_CASTERS) bits, exact in `f32`), and the light's direction
/// and apparent radius.
pub(crate) fn set_halo(block: &mut [u8], halo: &Halo) {
    let mut put = |at: usize, values: &[f32]| {
        block[at * 4..(at + values.len()) * 4].copy_from_slice(&f32_bytes(values));
    };
    put(CASTER_MASK, &[halo.mask as f32]);
    put(
        HALO_LIGHT,
        &[halo.dir[0], halo.dir[1], halo.dir[2], halo.radius],
    );
}

/// The matrix with its three axes as long as the first one (a sphere of the same radius).
pub(crate) fn round(world: DMat4) -> DMat4 {
    let radius = world.x_axis.truncate().length();
    let axis = |c: glam::DVec4| c.truncate().normalize_or_zero() * radius;
    DMat4::from_cols(
        axis(world.x_axis).extend(0.0),
        axis(world.y_axis).extend(0.0),
        axis(world.z_axis).extend(0.0),
        world.w_axis,
    )
}

/// Height of the eye above the object's ellipsoid in its "unit space" (`|eye - centre|` with the
/// axes divided by their lengths, minus 1; the axes are the matrix columns and their lengths the
/// semi-axes, so a uniform scale gives the altitude over the radius), in `f64` so a few units
/// above a planet thousands of units wide stay exact: the sphere impostors rely on it (see
/// `shaders/sphere.wgsl`). Negative inside the body; 0 if an axis has collapsed.
fn eye_altitude(world: &DMat4, eye: DVec3) -> f32 {
    let offset = eye - world.w_axis.truncate();
    let mut sum = 0.0;
    for column in [world.x_axis, world.y_axis, world.z_axis] {
        let semi = column.truncate().length();
        if semi <= 0.0 || !semi.is_finite() {
            return 0.0;
        }
        let along = column.truncate().dot(offset) / (semi * semi);
        sum += along * along;
    }
    (sum.sqrt() - 1.0) as f32
}

/// The planet part of the object block: `(kind, seed offset)`, `(scale, relief, coverage, caps)`,
/// the three palette colours, `(clouds, atmosphere, city lights, shell radius)` and the
/// atmosphere colour, `(ring opacity, inner, outer)` and the ring colour; all zero for an
/// ordinary mesh.
fn planet_block(planet: Option<&PlanetParams>) -> [f32; 36] {
    let mut block = [0.0; 36];
    if let Some(p) = planet {
        let [x, y, z] = p.seed_offset();
        block[..4].copy_from_slice(&[p.kind.shader_code() as f32, x, y, z]);
        block[4..8].copy_from_slice(&[p.scale, p.relief, p.coverage, p.caps]);
        for (i, colour) in p.palette.iter().enumerate() {
            block[8 + 4 * i..11 + 4 * i].copy_from_slice(colour);
        }
        let shell = atmosphere_shell(p.atmosphere);
        block[20..24].copy_from_slice(&[p.clouds, p.atmosphere, p.city_lights, shell]);
        block[24..27].copy_from_slice(&p.atmosphere_color);
        block[28..31].copy_from_slice(&[p.ring, p.ring_inner, p.ring_outer]);
        block[32..35].copy_from_slice(&p.ring_color);
    }
    block
}

/// The star part of the object block, in the slots of the planet data (see `shaders/star.wgsl`):
/// `(1, seed offset)`, `(intensity, granulation, corona, flare)`, `(light colour, ghosts)`,
/// `(streaks, streak length, halo, dispersion)` and `(flare phase)`.
fn star_block(s: &StarParams) -> [f32; 36] {
    let mut block = [0.0; 36];
    let [x, y, z] = s.seed_offset();
    block[..4].copy_from_slice(&[1.0, x, y, z]);
    block[4..8].copy_from_slice(&[s.intensity, s.granulation, s.corona, s.flare]);
    let [r, g, b] = s.color();
    block[8..12].copy_from_slice(&[r, g, b, s.ghosts as f32]);
    block[12..16].copy_from_slice(&[s.streaks as f32, s.streak_length, s.halo, s.dispersion]);
    block[16] = s.flare_phase();
    block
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
            faces: Arc::from([4]),
            material: 7,
            ..DrawObject::new(
                0,
                DMat4::from_translation(DVec3::new(1.0e9 + 3.0, 0.0, 0.0)),
            )
        };
        let bytes = object_bytes(
            &object,
            DVec3::new(1.0e9, 0.0, 0.0),
            false,
            (5, 9),
            Some(11),
        );
        assert_eq!(bytes.len() as u64, OBJECT_SIZE);
        let word = |i: usize| u32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!([word(32), word(33), word(34)], [7, 5, 9], "material slots");
        let float = |i: usize| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!(float(12), 3.0, "translation is relative to the eye");
        assert_eq!(float(28), 1.0, "selected flag");
        assert_eq!(float(29), 11.0, "offset of the highlighted faces");
    }

    #[test]
    fn highlight_words_form_a_bit_set_over_several_words() {
        assert!(highlight_words(&[]).is_empty());
        assert_eq!(highlight_words(&[0]), [1, 1]);
        // Faces 0 and 31 share the first word, 32 starts the second, 70 is in the third.
        assert_eq!(
            highlight_words(&[70, 0, 32, 31, 31]),
            [3, 1 | (1 << 31), 1, 1 << 6]
        );
    }

    #[test]
    fn highlight_table_holds_the_selected_set_then_the_mirror_set() {
        assert!(highlight_table(&[], &[]).is_empty());
        assert_eq!(highlight_table(&[0], &[]), [1, 1]);
        assert_eq!(highlight_table(&[0], &[33]), [1, 1, 2, 0, 2]);
        // Without selected faces the first set is there, empty, so the shader finds the second.
        assert_eq!(highlight_table(&[], &[1]), [0, 1, 2]);
    }

    #[test]
    fn normal_matrix_stays_perpendicular_under_non_uniform_scale() {
        let object = DrawObject::new(0, DMat4::from_scale(DVec3::new(4.0, 1.0, 1.0)));
        let bytes = object_bytes(&object, DVec3::ZERO, false, (0, 0), None);
        let float = |i: usize| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!(float(16), 0.25, "x normal shrinks when x stretches");
    }
}
