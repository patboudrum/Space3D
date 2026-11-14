//! The other bodies of the scene that shade a planet's halo, ground and ring (`eclipse` in
//! `shaders/eclipse.wgsl`): up to [`MAX_CASTERS`] planets and stars go to the frame's uniform
//! block (an ellipsoid and the ring it may carry), and each planet gets a bit mask of the ones
//! whose shadow may reach it (its shell, its ring). Mirror of `shadow_casters` of the path tracer
//! (`shaders/pathtrace_atmo.wgsl`), with the light at infinity.

use glam::{DMat4, DVec3};
use space3d_spacekit::atmosphere_shell;

use crate::mesh::{DrawObject, round};

/// Bodies the frame's block holds (the mask has a bit for each).
pub const MAX_CASTERS: usize = 8;

/// Floats per body: three axes, the centre, the ring and its seed (six `vec4`).
const CASTER_FLOATS: usize = 24;

/// Size in bytes of the casters part of the frame's block.
pub const CASTERS_BYTES: u64 = (MAX_CASTERS * CASTER_FLOATS * 4) as u64;

/// A body that can cast a shadow: its matrix (the columns are the axes of the ellipsoid) and how
/// far its shadow can reach in any direction (the larger of its radius and its ring's).
struct Body {
    world: DMat4,
    reach: f64,
    ring: [f32; 3],
    seed: [f32; 3],
}

/// The bodies of a frame and which drawn object each one is.
pub(crate) struct Casters {
    bodies: Vec<Body>,
    /// For each drawn object, its entry in `bodies`.
    slot: Vec<Option<usize>>,
}

impl Casters {
    /// The planets and stars among `objects` (in draw order). With more than [`MAX_CASTERS`] of
    /// them, the ones that look largest from `eye` (radius, ring included, over distance) are
    /// kept: they are the nearest and the biggest, so the shadows that show most. Ties go to the
    /// earlier object, so the choice is stable from frame to frame.
    pub fn new<'a>(objects: impl Iterator<Item = &'a DrawObject>, eye: DVec3) -> Self {
        let mut found: Vec<(usize, Body)> = Vec::new();
        let mut count = 0;
        for object in objects {
            let body = match (&object.planet, &object.star) {
                (Some(p), _) => Some((
                    object.world,
                    [p.ring, p.ring_inner, p.ring_outer],
                    p.seed_offset(),
                )),
                (None, Some(_)) => Some((round(object.world), [0.0; 3], [0.0; 3])),
                (None, None) => None,
            };
            if let Some((world, ring, seed)) = body {
                let radius = (0..3)
                    .map(|k| world.col(k).truncate().length())
                    .fold(0.0, f64::max);
                let extent = if ring[0] > 0.0 {
                    ring[2].max(1.0) as f64
                } else {
                    1.0
                };
                found.push((
                    count,
                    Body {
                        world,
                        reach: radius * extent,
                        ring,
                        seed,
                    },
                ));
            }
            count += 1;
        }
        if found.len() > MAX_CASTERS {
            let apparent =
                |b: &Body| b.reach / (b.world.col(3).truncate() - eye).length().max(1e-9);
            // Stable sort: equal sizes keep the draw order.
            found.sort_by(|a, b| apparent(&b.1).total_cmp(&apparent(&a.1)));
            found.truncate(MAX_CASTERS);
            found.sort_by_key(|(i, _)| *i);
        }
        let mut slot = vec![None; count];
        let mut bodies = Vec::with_capacity(found.len());
        for (i, body) in found {
            slot[i] = Some(bodies.len());
            bodies.push(body);
        }
        Self { bodies, slot }
    }

    /// The block `Globals::casters` is read from, camera-relative (`eye` in world space).
    pub fn floats(&self, eye: DVec3) -> Vec<f32> {
        let mut f = vec![0.0; MAX_CASTERS * CASTER_FLOATS];
        for (i, body) in self.bodies.iter().enumerate() {
            let out = &mut f[i * CASTER_FLOATS..(i + 1) * CASTER_FLOATS];
            let axis = |k: usize| body.world.col(k).truncate().as_vec3();
            for k in 0..3 {
                out[4 * k..4 * k + 3].copy_from_slice(&axis(k).to_array());
            }
            let centre = (body.world.col(3).truncate() - eye).as_vec3();
            out[12..15].copy_from_slice(&centre.to_array());
            out[16..19].copy_from_slice(&body.ring);
            out[21..24].copy_from_slice(&body.seed);
        }
        f
    }

    /// Bit mask of the bodies whose shadow may reach the `i`-th object (0 for an object that is
    /// not a planet): its halo, its ground or its ring, whichever reaches farthest.
    /// `to_light` is the direction towards the planet's light and `light_radius` the tangent of
    /// that light's apparent radius (see `halo_light.rs`). A body is kept when the cylinder it
    /// shades away from the light, widened by the penumbra, may touch what the planet extends to
    /// (its shell, its ring); the planet itself is left out (its night is the terminator's
    /// business and its ring shades the halo and the ground through `ring_light` and
    /// `ring_shadow_on_planet`).
    pub fn mask(&self, i: usize, object: &DrawObject, to_light: DVec3, light_radius: f64) -> u32 {
        let Some(planet) = object.planet.as_ref() else {
            return 0;
        };
        let to_light = to_light.normalize_or_zero();
        let centre = object.world.col(3).truncate();
        let radius = (0..3)
            .map(|k| object.world.col(k).truncate().length())
            .fold(0.0, f64::max);
        let shell = if planet.atmosphere > 0.0 {
            f64::from(atmosphere_shell(planet.atmosphere))
        } else {
            1.0
        };
        let ring = if planet.ring > 0.0 {
            f64::from(planet.ring_outer)
        } else {
            1.0
        };
        let shell = radius * shell.max(ring);
        let mut mask = 0;
        for (j, other) in self.bodies.iter().enumerate() {
            if self.slot.get(i) == Some(&Some(j)) {
                continue;
            }
            let rel = other.world.col(3).truncate() - centre;
            let along = rel.dot(to_light);
            let perp = (rel - to_light * along).length();
            let reach = other.reach + shell + light_radius * (along.abs() + shell);
            if along > -(other.reach + shell) && perp < reach {
                mask |= 1 << j;
            }
        }
        mask
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::halo_light::WORLD_LIGHT_RADIUS;
    use space3d_spacekit::{PlanetKind, PlanetParams};

    fn planet_at(x: f64, radius: f64, atmosphere: f32, ring: f32) -> DrawObject {
        DrawObject {
            planet: Some(PlanetParams {
                atmosphere,
                ring,
                ring_inner: 1.5,
                ring_outer: 3.0,
                ..PlanetParams::new(PlanetKind::Moon, 1)
            }),
            ..DrawObject::new(
                0,
                DMat4::from_translation(DVec3::new(x, 0.0, 0.0))
                    * DMat4::from_scale(DVec3::splat(radius)),
            )
        }
    }

    #[test]
    fn block_has_the_declared_size_and_is_camera_relative() {
        let objects = [planet_at(1.0e9 + 5.0, 2.0, 0.0, 0.0)];
        let casters = Casters::new(objects.iter(), DVec3::ZERO);
        let f = casters.floats(DVec3::new(1.0e9, 0.0, 0.0));
        assert_eq!(f.len() as u64 * 4, CASTERS_BYTES);
        assert_eq!(f[0], 2.0, "first axis");
        assert_eq!(f[12], 5.0, "centre relative to the eye");
    }

    #[test]
    fn mask_keeps_what_shades_the_shell_and_leaves_the_rest() {
        // Light along +x: a body on the light's side and on the axis shades the halo of the
        // planet at the origin; one far off the axis, or on the far side, does not.
        let light = DVec3::X;
        let objects = [
            planet_at(0.0, 1.0, 0.8, 0.0),
            planet_at(20.0, 2.0, 0.0, 0.0),
            planet_at(-20.0, 2.0, 0.0, 0.0),
            DrawObject {
                world: DMat4::from_translation(DVec3::new(10.0, 30.0, 0.0)),
                ..planet_at(0.0, 2.0, 0.0, 0.0)
            },
        ];
        let casters = Casters::new(objects.iter(), DVec3::ZERO);
        let mask = casters.mask(0, &objects[0], light, WORLD_LIGHT_RADIUS);
        assert_eq!(mask, 0b0010, "on the axis towards the light only");
        assert_eq!(
            casters.mask(1, &objects[1], light, WORLD_LIGHT_RADIUS),
            0,
            "nothing is on the light's side of the planet at 20"
        );
    }

    #[test]
    fn a_bare_planet_is_eclipsed_too() {
        // No halo: the ground still gets the shadow of a body on the line to the light.
        let objects = [
            planet_at(0.0, 1.0, 0.0, 0.0),
            planet_at(10.0, 2.0, 0.0, 0.0),
        ];
        let casters = Casters::new(objects.iter(), DVec3::ZERO);
        assert_eq!(
            casters.mask(0, &objects[0], DVec3::X, WORLD_LIGHT_RADIUS),
            0b10
        );
        // A body beside the line misses the ground but not a wide ring.
        let aside = |ring| {
            [
                planet_at(0.0, 1.0, 0.0, ring),
                DrawObject {
                    world: DMat4::from_translation(DVec3::new(10.0, 4.0, 0.0)),
                    ..planet_at(0.0, 1.0, 0.0, 0.0)
                },
            ]
        };
        let mask = |objects: &[DrawObject]| {
            Casters::new(objects.iter(), DVec3::ZERO).mask(
                0,
                &objects[0],
                DVec3::X,
                WORLD_LIGHT_RADIUS,
            )
        };
        assert_eq!(mask(&aside(0.0)), 0);
        assert_eq!(mask(&aside(1.0)), 0b10, "the ring (out to 3) reaches it");
    }

    #[test]
    fn a_ring_widens_what_counts_as_in_the_way() {
        let light = DVec3::X;
        let aside = |ring| DrawObject {
            world: DMat4::from_translation(DVec3::new(10.0, 4.0, 0.0))
                * DMat4::from_scale(DVec3::splat(1.0)),
            ..planet_at(0.0, 1.0, 0.0, ring)
        };
        let with = [planet_at(0.0, 1.0, 0.8, 0.0), aside(1.0)];
        let without = [planet_at(0.0, 1.0, 0.8, 0.0), aside(0.0)];
        assert_eq!(
            Casters::new(without.iter(), DVec3::ZERO).mask(
                0,
                &without[0],
                light,
                WORLD_LIGHT_RADIUS
            ),
            0
        );
        assert_eq!(
            Casters::new(with.iter(), DVec3::ZERO).mask(0, &with[0], light, WORLD_LIGHT_RADIUS),
            0b10
        );
    }

    #[test]
    fn beyond_the_limit_the_biggest_looking_bodies_are_kept() {
        // Ten bodies in draw order; the last two are the nearest, the first is the farthest.
        let objects: Vec<DrawObject> = (0..10)
            .map(|i| planet_at(100.0 - 10.0 * f64::from(i), 1.0, 0.0, 0.0))
            .collect();
        let casters = Casters::new(objects.iter(), DVec3::ZERO);
        assert_eq!(casters.bodies.len(), MAX_CASTERS);
        assert_eq!(casters.slot[0], None, "the farthest is dropped");
        assert_eq!(casters.slot[1], None, "so is the next one");
        assert_eq!(
            casters.slot[2],
            Some(0),
            "draw order is kept among the others"
        );
        assert_eq!(casters.slot[9], Some(7), "the nearest is in");
        // A big body far away still beats a small one close by.
        let mut objects = objects;
        objects[0] = planet_at(100.0, 80.0, 0.0, 0.0);
        let casters = Casters::new(objects.iter(), DVec3::ZERO);
        assert!(
            casters.slot[0].is_some(),
            "apparent size, not distance alone"
        );
    }
}
