//! Per-frame uniform block shared by the viewport shaders (`Globals` in the WGSL files).

use space3d_spacekit::{WorldLight, WorldParams};

use crate::ao::AoUniform;
use crate::camera::Camera;
use crate::casters::CASTERS_BYTES;
use crate::fog::FogUniform;
use crate::lamp_shadow::LAMP_BYTES;
use crate::lights::{DrawLight, LIGHTS_BYTES, lights_floats};
use crate::mesh::f32_bytes;
use crate::pass::Pass;
use crate::postfx::PostUniform;
use crate::window::Window;

/// Size in bytes of the uniform block: one `mat4x4`, twenty `vec4` (the last four are the fog),
/// the lights, then the shadows (five `vec4` and four `mat4x4`), the occlusion (one `vec4`), the
/// post-processing (two `vec4`), the export window (two `vec4`), the render pass (one `vec4`) and
/// the bodies that shade the halos (`casters.rs`) and the maps of the shadowed lamps
/// (`lamp_shadow.rs`).
pub const GLOBALS_SIZE: u64 = (16 + 20 * 4) * 4
    + LIGHTS_BYTES
    + SHADOW_BYTES
    + 16
    + 32
    + 32
    + 16
    + CASTERS_BYTES
    + LAMP_BYTES;

/// Bytes of the shadow part of the block.
const SHADOW_BYTES: u64 = (5 * 4 + 4 * 16) * 4;

/// What the depth-of-field pass needs, already worked out for this frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct LensUniform {
    /// Distance in focus.
    pub focus: f32,
    /// Blur radius in pixels of something infinitely far away.
    pub far_px: f32,
    /// Largest blur radius drawn, in pixels.
    pub cap_px: f32,
    /// Depth of field on.
    pub dof: bool,
}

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
pub(crate) fn globals_bytes(
    camera: &Camera,
    (size, window): ([u32; 2], Option<&Window>),
    (world, light): (&WorldParams, &WorldLight),
    lights: &[DrawLight],
    (lens, fog, shadow, ao, post): (LensUniform, FogUniform, &[f32], AoUniform, PostUniform),
    pass: Pass,
    (casters, lamp_shadows): (&[f32], &[f32]),
) -> Vec<u8> {
    // A tile of an export is drawn through its part of the frustum of the whole image.
    let aspect = window.map_or(size[0] as f32 / size[1].max(1) as f32, Window::aspect);
    let (right, up, forward) = camera.basis();
    let tan_half = (camera.fov_y * 0.5).tan() as f32;
    let eye = camera.eye();
    let (spacing, lod_blend) = grid_lod(camera.distance);
    let period = spacing * 100.0;

    let mut f = Vec::with_capacity(64);
    // The TAA shifts the projection by a sub-pixel amount: a translation in clip space.
    let jitter = glam::Mat4::from_translation(glam::Vec3::new(post.jitter[0], post.jitter[1], 0.0));
    let tile = window.map_or(glam::Mat4::IDENTITY, |w| w.matrix(size));
    f.extend_from_slice(&(jitter * tile * camera.view_proj(aspect)).to_cols_array());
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
    // The world: key light, ambient light, then the sky parameters (see `shaders/sky.wgsl`).
    let vec4 = |v: [f32; 3], w: f32| [v[0], v[1], v[2], w];
    f.extend(vec4(light.key_dir, 0.0));
    f.extend(vec4(light.key_color, 0.0));
    f.extend(vec4(light.ambient_down, 0.0));
    f.extend(vec4(light.ambient_up, 0.0));
    f.extend(vec4(world.seed_offset(), world.star_density));
    f.extend([
        world.star_brightness,
        world.nebula_amount,
        world.nebula_scale,
        world.nebula_glow,
    ]);
    for colour in world.palette {
        f.extend(vec4(colour, 0.0));
    }
    f.extend([lens.focus, lens.far_px, lens.cap_px, f32::from(lens.dof)]);
    f.extend(fog.floats());
    f.extend(lights_floats(camera, lights));
    f.extend_from_slice(shadow);
    f.extend(ao.floats());
    f.extend(post.floats());
    // The window: `ndc_full = ndc * xy + zw`, and the pixel of the whole image at the target's
    // top-left corner.
    f.extend(window.map_or([1.0, 1.0, 0.0, 0.0], |w| w.scale_offset(size)));
    f.extend(window.map_or([0.0; 4], |w| {
        [w.origin[0] as f32, w.origin[1] as f32, 0.0, 0.0]
    }));
    f.extend([pass.shader_mode(), 0.0, 0.0, 0.0]);
    f.extend_from_slice(casters);
    f.extend_from_slice(lamp_shadows);
    f32_bytes(&f)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shadow::CascadeSet;
    use space3d_spacekit::lighting;

    #[test]
    fn block_has_the_declared_size() {
        let bytes = globals_bytes(
            &Camera::default(),
            ([150, 100], None),
            (&WorldParams::default(), &lighting(&WorldParams::default())),
            &[],
            (
                LensUniform::default(),
                FogUniform::default(),
                &CascadeSet::floats(None),
                AoUniform::default(),
                PostUniform::default(),
            ),
            Pass::Beauty,
            (
                &[0.0; CASTERS_BYTES as usize / 4],
                &[0.0; LAMP_BYTES as usize / 4],
            ),
        );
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
