//! Per-frame uniform block shared by the viewport shaders (`Globals` in the WGSL files).

use crate::camera::Camera;
use crate::mesh::f32_bytes;

/// Size in bytes of the uniform block: one `mat4x4` + eight `vec4`.
pub const GLOBALS_SIZE: u64 = (16 + 8 * 4) * 4;

/// Width of the selection outline, in pixels.
pub const OUTLINE_PIXELS: f32 = 2.5;

/// Grid spacing for the current zoom: the decade just below `distance / 10`, plus how far
/// (0..1) we are towards the next decade, used to cross-fade grid levels.
fn grid_lod(distance: f64) -> (f64, f32) {
    let l = distance.max(1e-9).log10();
    let decade = l.floor();
    (10f64.powf(decade - 1.0), (l - decade) as f32)
}

/// Serializes everything the shaders need for one frame, camera-relative.
pub fn globals_bytes(camera: &Camera, size: [u32; 2], light_dir: [f32; 3]) -> Vec<u8> {
    let aspect = size[0] as f32 / size[1].max(1) as f32;
    let (right, up, forward) = camera.basis();
    let tan_half = (camera.fov_y * 0.5).tan() as f32;
    let eye = camera.eye();
    let (spacing, lod_blend) = grid_lod(camera.distance);
    let period = spacing * 100.0;

    let mut f = Vec::with_capacity(48);
    f.extend_from_slice(&camera.view_proj(aspect).to_cols_array());
    f.extend([right.x, right.y, right.z, tan_half * aspect]);
    f.extend([up.x, up.y, up.z, tan_half]);
    f.extend([forward.x, forward.y, forward.z, camera.near() as f32]);
    // Grid: spacing, eye position modulo the coarsest line period (keeps f32 exact), LOD blend.
    f.extend([
        spacing as f32,
        eye.x.rem_euclid(period) as f32,
        eye.z.rem_euclid(period) as f32,
        lod_blend,
    ]);
    // Plane height and world axes relative to the eye, horizon fade distance.
    f.extend([
        (-eye.y) as f32,
        (-eye.x) as f32,
        (-eye.z) as f32,
        (camera.distance * 30.0) as f32,
    ]);
    f.extend([
        2.0 / size[0].max(1) as f32,
        2.0 / size[1].max(1) as f32,
        OUTLINE_PIXELS,
        0.0,
    ]);
    f.extend([light_dir[0], light_dir[1], light_dir[2], 0.0]);
    f.extend([0.0; 4]); // spare
    f32_bytes(&f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_has_the_declared_size() {
        let bytes = globals_bytes(&Camera::default(), [150, 100], [0.3, 0.8, 0.5]);
        assert_eq!(bytes.len() as u64, GLOBALS_SIZE);
    }

    #[test]
    fn grid_lod_follows_decades() {
        assert_eq!(grid_lod(10.0).0, 1.0);
        let (s, blend) = grid_lod(99.0);
        assert_eq!(s, 1.0);
        assert!(blend > 0.9);
        assert_eq!(grid_lod(100.0).0, 10.0);
    }
}
