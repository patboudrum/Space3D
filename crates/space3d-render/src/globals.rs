//! Per-frame uniform block shared by the viewport shaders (`Globals` in the WGSL files).

use glam::DVec3;

use crate::camera::Camera;

/// Size in bytes of the uniform block: one `mat4x4` + eight `vec4`.
pub const GLOBALS_SIZE: u64 = (16 + 8 * 4) * 4;

/// Half-size of the test cube.
const CUBE_HALF_SIZE: f32 = 1.0;
/// The test cube rests on the ground plane (y = 0).
pub const CUBE_CENTER: DVec3 = DVec3::new(0.0, CUBE_HALF_SIZE as f64, 0.0);

/// Grid spacing for the current zoom: the decade just below `distance / 10`, plus how far
/// (0..1) we are towards the next decade, used to cross-fade grid levels.
fn grid_lod(distance: f64) -> (f64, f32) {
    let l = distance.max(1e-9).log10();
    let decade = l.floor();
    (10f64.powf(decade - 1.0), (l - decade) as f32)
}

/// Serializes everything the shaders need for one frame, camera-relative.
pub fn globals_bytes(camera: &Camera, aspect: f32, light_dir: [f32; 3]) -> Vec<u8> {
    let (right, up, forward) = camera.basis();
    let tan_half = (camera.fov_y * 0.5).tan() as f32;
    let eye = camera.eye();
    let (spacing, lod_blend) = grid_lod(camera.distance);
    let period = spacing * 100.0;
    let cube = camera.to_camera_relative(CUBE_CENTER);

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
    f.extend([cube.x, cube.y, cube.z, CUBE_HALF_SIZE]);
    f.extend([light_dir[0], light_dir[1], light_dir[2], 0.0]);
    f.extend([0.0; 4]); // spare
    crate::cube::f32_bytes(&f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_has_the_declared_size() {
        let bytes = globals_bytes(&Camera::default(), 1.5, [0.3, 0.8, 0.5]);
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
