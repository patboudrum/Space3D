//! The light a planet is lit by in the viewport: its day / night side, its ring, its halo and the
//! shadows the other bodies cast on the halo. Like the path tracer (`key_light` in
//! `shaders/pathtrace_atmo.wgsl`) it is the first light of the scene, seen from the planet's
//! centre, and its apparent size sets the penumbra of an eclipse; a scene without lights keeps
//! the world's key light (a Sun-sized disc).

use glam::DVec3;
use space3d_spacekit::LightKind;

use crate::casters::Casters;
use crate::lights::DrawLight;
use crate::mesh::DrawObject;

/// Tangent of the apparent radius of the world's key light (a Sun: half a degree across); keep in
/// step with `body_light_radius` of `mesh_lit.wgsl`.
pub const WORLD_LIGHT_RADIUS: f64 = 0.0047;

/// Widest apparent radius kept (tangent; about 45 degrees): a planet inside a big ball light.
const MAX_RADIUS: f64 = 1.0;

/// What a drawn object's block carries about its light: the bodies that shade its halo (a bit
/// each, see [`Casters::mask`]), the direction towards its light and the tangent of that light's
/// apparent radius.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Halo {
    pub mask: u32,
    pub dir: [f32; 3],
    pub radius: f32,
}

/// The [`Halo`] of each of `drawable` (in draw order). Only planets use it.
pub(crate) fn halos<'a>(
    drawable: impl Iterator<Item = &'a DrawObject>,
    casters: &Casters,
    lights: &[DrawLight],
    world_key: DVec3,
) -> Vec<Halo> {
    drawable
        .enumerate()
        .map(|(i, object)| {
            let (dir, radius) = halo_light(lights, world_key, object.world.col(3).truncate());
            Halo {
                mask: casters.mask(i, object, dir, radius),
                dir: dir.as_vec3().to_array(),
                radius: radius as f32,
            }
        })
        .collect()
}

/// The light of a planet centred at `centre` (world space): the direction towards it (unit) and
/// the tangent of its apparent radius. `world_key` is the direction of the world's key light, used
/// when the scene has no light (or the first one sits on the planet's centre).
pub(crate) fn halo_light(lights: &[DrawLight], world_key: DVec3, centre: DVec3) -> (DVec3, f64) {
    let Some(first) = lights.first() else {
        return (world_key, WORLD_LIGHT_RADIUS);
    };
    let light = &first.light;
    let shine = (-first.world.z_axis.truncate()).normalize_or_zero();
    if light.kind == LightKind::Sun {
        let half = f64::from(light.size).to_radians() * 0.5;
        return (-shine, half.min(1.5).tan());
    }
    let to = first.world.w_axis.truncate() - centre;
    let dist = to.length();
    if dist < 1e-9 {
        return (world_key, WORLD_LIGHT_RADIUS);
    }
    // A ball: its radius. A rectangle: the disc of the same area.
    let radius = match light.kind {
        LightKind::Area => {
            (f64::from(light.size) * f64::from(light.height) / std::f64::consts::PI).sqrt()
        }
        _ => f64::from(light.size),
    };
    (to / dist, (radius / dist).min(MAX_RADIUS))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DMat4;
    use space3d_spacekit::LightParams;

    fn light(kind: LightKind, size: f32, at: DVec3) -> DrawLight {
        DrawLight {
            light: LightParams {
                size,
                height: 2.0,
                ..LightParams::new(kind)
            },
            world: DMat4::from_translation(at),
        }
    }

    #[test]
    fn without_lights_the_world_key_and_its_sun_sized_disc_are_kept() {
        let (dir, radius) = halo_light(&[], DVec3::Y, DVec3::ZERO);
        assert_eq!((dir, radius), (DVec3::Y, WORLD_LIGHT_RADIUS));
    }

    #[test]
    fn a_sun_gives_its_direction_and_its_diameter() {
        // Shines along -Z, so it lies towards +Z; one degree across.
        let l = [light(LightKind::Sun, 1.0, DVec3::ZERO)];
        let (dir, radius) = halo_light(&l, DVec3::Y, DVec3::new(5.0, 0.0, 0.0));
        assert!((dir - DVec3::Z).length() < 1e-12);
        assert!((radius - 0.5f64.to_radians().tan()).abs() < 1e-12);
    }

    #[test]
    fn a_ball_looks_smaller_from_farther_away() {
        let l = [light(LightKind::Point, 2.0, DVec3::new(100.0, 0.0, 0.0))];
        let (dir, near) = halo_light(&l, DVec3::Y, DVec3::ZERO);
        assert!((dir - DVec3::X).length() < 1e-12);
        assert!((near - 0.02).abs() < 1e-12, "radius over distance");
        let (_, far) = halo_light(&l, DVec3::Y, DVec3::new(-100.0, 0.0, 0.0));
        assert!((far - 0.01).abs() < 1e-12);
    }

    #[test]
    fn a_rectangle_counts_as_the_disc_of_its_area() {
        let l = [light(LightKind::Area, 2.0, DVec3::new(0.0, 0.0, 50.0))];
        let (_, radius) = halo_light(&l, DVec3::Y, DVec3::ZERO);
        let expected = (4.0 / std::f64::consts::PI).sqrt() / 50.0;
        assert!((radius - expected).abs() < 1e-12);
    }

    #[test]
    fn a_light_on_the_centre_or_around_it_stays_finite() {
        let on = [light(LightKind::Point, 1.0, DVec3::ZERO)];
        assert_eq!(
            halo_light(&on, DVec3::Y, DVec3::ZERO),
            (DVec3::Y, WORLD_LIGHT_RADIUS)
        );
        let inside = [light(LightKind::Point, 50.0, DVec3::new(1.0, 0.0, 0.0))];
        assert_eq!(halo_light(&inside, DVec3::Y, DVec3::ZERO).1, MAX_RADIUS);
    }
}
