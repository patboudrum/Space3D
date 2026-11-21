//! The base colour picture of a material on the CPU: the same lookup as the GPU tracer's
//! (`pathtrace_layers.wgsl`), bilinear and repeating, on the picture at its own size (the GPU
//! resamples it onto a square layer; at the sizes people use the two agree to a texel).

use std::sync::OnceLock;

use glam::{Vec2, Vec3};
use space3d_mesh::ImageData;

use crate::bvh::Tri;
use crate::material::PtMaterial;

/// sRGB byte to linear light.
fn decode(byte: u8) -> f32 {
    static TABLE: OnceLock<[f32; 256]> = OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|i| {
            let c = i as f32 / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        })
    })[usize::from(byte)]
}

/// The picture's linear colour at `st` (UV times the material's scale; `v` runs up, the first
/// row of the picture is its top).
pub(super) fn sample(image: &ImageData, st: Vec2) -> Vec3 {
    let [w, h] = image.size.map(|v| v as usize);
    if w == 0 || h == 0 || image.rgba.len() < w * h * 4 {
        return Vec3::ONE;
    }
    // Texel centres sit at half integers.
    let p = Vec2::new(st.x * w as f32 - 0.5, (1.0 - st.y) * h as f32 - 0.5);
    let (x0, y0) = (p.x.floor(), p.y.floor());
    let (fx, fy) = (p.x - x0, p.y - y0);
    let texel = |dx: i64, dy: i64| {
        let x = (x0 as i64 + dx).rem_euclid(w as i64) as usize;
        let y = (y0 as i64 + dy).rem_euclid(h as i64) as usize;
        let at = (y * w + x) * 4;
        Vec3::new(
            decode(image.rgba[at]),
            decode(image.rgba[at + 1]),
            decode(image.rgba[at + 2]),
        )
    };
    let top = texel(0, 0).lerp(texel(1, 0), fx);
    let bottom = texel(0, 1).lerp(texel(1, 1), fx);
    top.lerp(bottom, fy)
}

/// `m` with its base colour multiplied by its picture at the point of `tri` with barycentric
/// weights `b` (of the corners 1 and 2); `None` when the material has no usable picture.
pub(super) fn tinted(
    images: &[ImageData],
    m: &PtMaterial,
    tri: &Tri,
    b: (f32, f32),
) -> Option<PtMaterial> {
    let image = images.get(m.base_map? as usize)?;
    let [a, c1, c2] = tri.uv.map(Vec2::from);
    let uv = a * (1.0 - b.0 - b.1) + c1 * b.0 + c2 * b.1;
    let colour = Vec3::from(m.base_color) * sample(image, uv * m.uv_scale);
    Some(PtMaterial {
        base_color: colour.to_array(),
        ..*m
    })
}
