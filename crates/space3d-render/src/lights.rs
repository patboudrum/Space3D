//! Scene lights as the shaders take them: the first [`MAX_LIGHTS`] lights, camera-relative.

use glam::{DMat4, DVec3};
use space3d_spacekit::{LightKind, LightParams, MAX_LIGHTS};

use crate::camera::Camera;

/// One light of the scene: its settings and the node's local-to-world matrix. The light sits at
/// the matrix's translation and shines along its local `-Z`; an area light's width runs along
/// the local `X` axis and its height along `Y` (the matrix's scale does not resize it).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawLight {
    /// What the light is.
    pub light: LightParams,
    /// Local-to-world matrix of its node.
    pub world: DMat4,
}

/// Floats per light in the uniform block: four `vec4`.
const LIGHT_FLOATS: usize = 16;

/// The lights the shaders can use: valid settings and a finite matrix.
pub(crate) fn valid(lights: &[DrawLight]) -> Vec<DrawLight> {
    let ok = |l: &&DrawLight| l.light.validate().is_ok() && l.world.is_finite();
    lights.iter().filter(ok).copied().collect()
}

fn unit(v: DVec3, fallback: DVec3) -> DVec3 {
    let n = v.normalize_or_zero();
    if n == DVec3::ZERO { fallback } else { n }
}

/// Serializes the count then `MAX_LIGHTS` slots of four `vec4` each (see `viewport_common.wgsl`):
/// position (a sun: the direction towards it) and kind, radiance and size, shine axis and
/// height, width axis. Unused slots are zero.
pub(crate) fn lights_floats(camera: &Camera, lights: &[DrawLight]) -> Vec<f32> {
    let lights = &lights[..lights.len().min(MAX_LIGHTS)];
    let mut f = vec![0.0f32; 4 + MAX_LIGHTS * LIGHT_FLOATS];
    f[0] = lights.len() as f32;
    for (i, l) in lights.iter().enumerate() {
        let shine = unit(-l.world.z_axis.truncate(), DVec3::NEG_Z);
        let width = unit(l.world.x_axis.truncate(), DVec3::X);
        let place = match l.light.kind {
            LightKind::Sun => (-shine).as_vec3(),
            _ => camera.to_camera_relative(l.world.w_axis.truncate()),
        };
        let kind = match l.light.kind {
            LightKind::Sun => 0.0,
            LightKind::Point => 1.0,
            LightKind::Area => 2.0,
        };
        let [r, g, b] = l.light.radiance();
        let (shine, width) = (shine.as_vec3(), width.as_vec3());
        let slot = 4 + i * LIGHT_FLOATS;
        f[slot..slot + LIGHT_FLOATS].copy_from_slice(&[
            place.x,
            place.y,
            place.z,
            kind, //
            r,
            g,
            b,
            l.light.size, //
            shine.x,
            shine.y,
            shine.z,
            l.light.height, //
            width.x,
            width.y,
            width.z,
            0.0,
        ]);
    }
    f
}

/// Size in bytes of the lights part of the uniform block.
pub(crate) const LIGHTS_BYTES: u64 = (4 + MAX_LIGHTS * LIGHT_FLOATS) as u64 * 4;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_has_the_declared_size() {
        let f = lights_floats(&Camera::default(), &[]);
        assert_eq!(f.len() as u64 * 4, LIGHTS_BYTES);
    }

    #[test]
    fn extra_lights_are_dropped_and_a_sun_stores_its_direction() {
        let sun = DrawLight {
            light: LightParams::new(LightKind::Sun),
            world: DMat4::IDENTITY,
        };
        let f = lights_floats(&Camera::default(), &[sun; MAX_LIGHTS + 3]);
        assert_eq!(f[0] as usize, MAX_LIGHTS);
        // Shines along -Z, so the direction towards it is +Z.
        assert_eq!(&f[4..8], &[0.0, 0.0, 1.0, 0.0]);
    }
}
