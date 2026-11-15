//! Shadow maps of the scene's suns, for the volumes of haze: a sun lamp among the first
//! `MAX_LAMP_SHADOWS` gets orthographic cascades, fitted to the view like those of the key light
//! (`shadow::fit`, with the sun's own direction) and drawn into the layers of its slot in the
//! lamps' map array. A sun is infinitely far, so there is no cube: one cascade per slice of the
//! view, and the lookup in `volumes.wgsl` (`vl_sun_map`) is the one of the key light's cascades.

use glam::DVec3;
use space3d_spacekit::{MAX_CASCADES, ShadowParams};

use crate::camera::Camera;
use crate::lamp_shadow::LampShadow;
use crate::shadow::{CascadeSet, Sphere};

/// Floats of a sun's block in the globals (`SunShadow` of `viewport_common.wgsl`): the splits, the
/// texel sizes and the depth ranges (one `vec4` each) then the matrices of the cascades.
pub(crate) const SUN_FLOATS: usize = 3 * MAX_CASCADES + MAX_CASCADES * 16;

/// The direction towards the sun that the lamp `world` (its matrix) shines from: the lamp shines
/// along its `-Z`.
pub(crate) fn to_sun(z_axis: DVec3) -> DVec3 {
    z_axis.try_normalize().unwrap_or(DVec3::Z)
}

/// The globals block of one sun: splits, texels, ranges, then the matrices. All zero without maps.
pub(crate) fn floats(set: Option<&CascadeSet>) -> [f32; SUN_FLOATS] {
    let mut f = [0.0f32; SUN_FLOATS];
    let Some(set) = set else { return f };
    for i in 0..MAX_CASCADES {
        f[i] = set.splits[i] as f32;
        if let Some(c) = set.cascades.get(i) {
            f[MAX_CASCADES + i] = c.texel;
            f[2 * MAX_CASCADES + i] = c.range;
            let at = 3 * MAX_CASCADES + i * 16;
            f[at..at + 16].copy_from_slice(&c.view_proj.to_cols_array());
        }
    }
    f
}

impl LampShadow {
    /// Fits the cascades of a sun to `camera` seen at `aspect` and to what casts (`casters`, the
    /// bounding spheres of the objects, on screen or not). `params` already carry the side of the
    /// lamps' maps as their resolution. A lamp that is not a sun is left alone.
    pub fn fit(
        &mut self,
        (camera, aspect): (&Camera, f64),
        params: &ShadowParams,
        casters: &[Sphere],
    ) {
        if let Some(to_sun) = self.sun {
            self.set = Some(crate::shadow::fit(camera, aspect, params, to_sun, casters));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lights::DrawLight;
    use glam::{DMat4, DQuat, Vec4};
    use space3d_spacekit::{LightKind, LightParams};

    fn sun_shining(towards: DVec3) -> DrawLight {
        DrawLight {
            light: LightParams::new(LightKind::Sun),
            world: DMat4::from_quat(DQuat::from_rotation_arc(DVec3::NEG_Z, towards)),
        }
    }

    fn params() -> ShadowParams {
        ShadowParams {
            enabled: true,
            resolution: 512,
            ..ShadowParams::default()
        }
    }

    #[test]
    fn the_direction_towards_a_sun_is_opposite_to_where_it_shines() {
        let light = sun_shining(DVec3::NEG_Y);
        assert!((to_sun(light.world.z_axis.truncate()) - DVec3::Y).length() < 1e-12);
        assert_eq!(to_sun(DVec3::ZERO), DVec3::Z);
    }

    #[test]
    fn only_a_sun_gets_cascades_and_they_cover_the_view() {
        let camera = Camera::default();
        let lights = [
            sun_shining(DVec3::new(0.3, -1.0, 0.2).normalize()),
            DrawLight {
                light: LightParams::new(LightKind::Point),
                world: DMat4::IDENTITY,
            },
        ];
        let mut lamps = crate::lamp_shadow::select(&camera, &lights, &params());
        assert_eq!(lamps.len(), 2);
        for lamp in &mut lamps {
            lamp.fit((&camera, 1.5), &params(), &[]);
        }
        assert!(lamps[1].set.is_none(), "a point lamp has no cascades");
        let set = lamps[0].set.as_ref().expect("the sun is fitted");
        assert_eq!(set.cascades.len(), params().cascades as usize);
        // The point the camera looks at lands inside the first cascade whose split it is under.
        let (_, _, forward) = camera.basis_f64();
        let z = 0.5 * (camera.near() + set.splits[0]);
        let clip = set.cascades[0].view_proj * Vec4::from(((forward * z).as_vec3(), 1.0));
        assert!(clip.x.abs() < 1.0 && clip.y.abs() < 1.0, "{clip}");
    }

    #[test]
    fn the_block_holds_splits_texels_ranges_then_matrices() {
        let camera = Camera::default();
        let set = crate::shadow::fit(&camera, 1.5, &params(), DVec3::Y, &[]);
        let f = floats(Some(&set));
        assert_eq!(f.len(), 76);
        assert_eq!(f[0], set.splits[0] as f32);
        assert_eq!(f[3], set.splits[3] as f32);
        assert_eq!(f[4], set.cascades[0].texel);
        assert_eq!(f[8 + 3], set.cascades[3].range);
        assert_eq!(&f[12..28], &set.cascades[0].view_proj.to_cols_array());
        assert_eq!(&f[60..76], &set.cascades[3].view_proj.to_cols_array());
        assert!(floats(None).iter().all(|&v| v == 0.0));
    }
}
