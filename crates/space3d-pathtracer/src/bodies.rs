//! Planets, their rings and stars: spheres and discs the tracer intersects analytically (no
//! triangles), with the viewport's own procedural look (`planet_surface.wgsl`,
//! `ring_surface.wgsl`) and stars as light sources.

use glam::{DMat4, DVec3};
use space3d_spacekit::{PlanetParams, StarParams, atmosphere_shell};

use crate::scene::PtScene;
use crate::upload::bytes;

/// Most planets and stars one render handles (the first ones of the scene; every ray tests all).
pub const MAX_BODIES: usize = 32;

/// How bright a star shines, in radiances: a star of `intensity` 1 lights a surface this many
/// radii away like a sun light of intensity 1 would (`E = pi L (r / d)^2`, so `L` is the
/// square of this distance). A star far closer than that to a surface is much brighter than any
/// lamp, one far beyond it much dimmer.
pub const STAR_REFERENCE_DISTANCE: f32 = 10.0;

/// A planet: its look and its node's local-to-world matrix. The columns give the planet's axes
/// (the ring lies in its `xz` plane, the poles along `y`) and their lengths its semi-axes: a
/// uniform scale makes a sphere, a non-uniform one an ellipsoid (an oblate world, a squashed
/// moon) whose surface, ring and atmosphere follow the stretch. A shear is ignored.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PtPlanet {
    /// What the planet looks like (ring included).
    pub planet: PlanetParams,
    /// Local-to-world matrix of its node.
    pub world: DMat4,
    /// Identifier of its pixels in the ID pass (24 bits, 0 = none; see [`crate::PtObject::id`]).
    pub id: u32,
}

/// A star: a sphere (its radius is the length of the matrix's first column) that glows and
/// lights everything else (it is sampled like a lamp, and seen by the camera and in reflections).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PtStar {
    /// What the star looks like (only the temperature, intensity and granulation matter here:
    /// the lens flare belongs to the compositing).
    pub star: StarParams,
    /// Local-to-world matrix of its node.
    pub world: DMat4,
    /// Identifier of its pixels in the ID pass (24 bits, 0 = none; see [`crate::PtObject::id`]).
    pub id: u32,
}

/// Identifiers are 24 bits: what a `f32` holds exactly, and what the viewport's ID pass has.
pub(crate) const ID_MASK: u32 = 0x00ff_ffff;

/// `vec4` per body in the shader (see `Body` in `pathtrace_bodies.wgsl`).
const VEC4S: usize = 14;
/// Bytes of the whole uniform array.
pub(crate) const BODIES_SIZE: u64 = (MAX_BODIES * VEC4S * 16) as u64;

/// The unit axes of a node: its matrix columns, or the world's if they are degenerate.
fn axes(world: &DMat4) -> [[f32; 3]; 3] {
    let col = |c: glam::DVec4, fallback: DVec3| {
        let v = c.truncate().normalize_or_zero();
        let v = if v == DVec3::ZERO { fallback } else { v };
        v.as_vec3().to_array()
    };
    [
        col(world.x_axis, DVec3::X),
        col(world.y_axis, DVec3::Y),
        col(world.z_axis, DVec3::Z),
    ]
}

/// The semi-axes of a body: the column lengths for a planet, the first one three times for a
/// star (stars stay round). `None` unless all are finite and positive.
fn semi_axes(world: &DMat4, star: bool) -> Option<DVec3> {
    let x = world.x_axis.truncate().length();
    let semi = if star {
        DVec3::splat(x)
    } else {
        DVec3::new(
            x,
            world.y_axis.truncate().length(),
            world.z_axis.truncate().length(),
        )
    };
    let valid = world.is_finite() && semi.to_array().iter().all(|r| *r > 0.0 && r.is_finite());
    valid.then_some(semi)
}

/// The head of a body's block: `(centre relative to the eye, bounding radius)`, the three axes
/// (`w` of the first = 1 for a star, `w` of the third = the identifier) and the semi-axes.
fn head(world: &DMat4, eye: DVec3, star: bool, id: u32) -> Option<Vec<f32>> {
    let semi = semi_axes(world, star)?;
    let radius = semi.max_element();
    let c = (world.w_axis.truncate() - eye).as_vec3();
    let [x, y, z] = axes(world);
    let mut out = vec![c.x, c.y, c.z, radius as f32];
    out.extend([x[0], x[1], x[2], f32::from(u8::from(star))]);
    out.extend([y[0], y[1], y[2], 0.0]);
    out.extend([z[0], z[1], z[2], (id & ID_MASK) as f32]);
    out.extend([semi.x as f32, semi.y as f32, semi.z as f32, 0.0]);
    Some(out)
}

fn planet_block(p: &PlanetParams) -> Vec<f32> {
    let [x, y, z] = p.seed_offset();
    let mut out = vec![p.kind.shader_code() as f32, x, y, z];
    out.extend([p.scale, p.relief, p.coverage, p.caps]);
    out.extend([
        p.clouds,
        p.atmosphere,
        p.city_lights,
        atmosphere_shell(p.atmosphere),
    ]);
    for c in p.palette {
        out.extend([c[0], c[1], c[2], 0.0]);
    }
    out.extend([p.ring, p.ring_inner, p.ring_outer, 0.0]);
    out.extend([p.ring_color[0], p.ring_color[1], p.ring_color[2], 0.0]);
    out.extend([
        p.atmosphere_color[0],
        p.atmosphere_color[1],
        p.atmosphere_color[2],
        0.0,
    ]);
    out
}

/// The radiance a star's surface emits at its centre, before limb darkening and granulation.
pub(crate) fn star_radiance(s: &StarParams) -> [f32; 3] {
    let k = s.intensity * STAR_REFERENCE_DISTANCE * STAR_REFERENCE_DISTANCE;
    s.color().map(|c| c * k)
}

fn star_block(s: &StarParams) -> Vec<f32> {
    let [x, y, z] = s.seed_offset();
    let [r, g, b] = star_radiance(s);
    let mut out = vec![1.0, x, y, z];
    out.extend([s.intensity, s.granulation, 0.0, 0.0]);
    out.extend([0.0; 4]);
    out.extend([r, g, b, 0.0]);
    out.extend([0.0; 5 * 4]);
    out
}

/// The uniform array of bodies (planets first, then stars) and how many there are. Invalid
/// planets and stars are left out, so are those past [`MAX_BODIES`].
pub(crate) fn body_bytes(scene: &PtScene, eye: DVec3) -> (Vec<u8>, u32) {
    let planets = scene
        .planets
        .iter()
        .filter(|b| b.planet.validate().is_ok())
        .filter_map(|b| {
            Some([head(&b.world, eye, false, b.id)?, planet_block(&b.planet)].concat())
        });
    let stars = scene
        .stars
        .iter()
        .filter(|b| b.star.validate().is_ok())
        .filter_map(|b| Some([head(&b.world, eye, true, b.id)?, star_block(&b.star)].concat()));
    let mut floats = Vec::new();
    let mut count = 0;
    for block in planets.chain(stars).take(MAX_BODIES) {
        debug_assert_eq!(block.len(), VEC4S * 4);
        floats.extend(block);
        count += 1;
    }
    floats.resize(MAX_BODIES * VEC4S * 4, 0.0);
    (bytes(&floats), count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use space3d_spacekit::{PlanetKind, StarKind};

    fn scene(planets: usize, stars: usize) -> PtScene {
        PtScene {
            planets: vec![
                PtPlanet {
                    planet: PlanetParams::new(PlanetKind::Gas, 1),
                    world: DMat4::from_scale(DVec3::splat(2.0)),
                    id: 0,
                };
                planets
            ],
            stars: vec![
                PtStar {
                    star: StarParams::new(StarKind::Sun, 1),
                    world: DMat4::IDENTITY,
                    id: 0,
                };
                stars
            ],
            ..PtScene::default()
        }
    }

    #[test]
    fn the_array_is_always_full_size_and_counts_the_valid_bodies() {
        let (data, n) = body_bytes(&scene(2, 1), DVec3::ZERO);
        assert_eq!((n, data.len() as u64), (3, BODIES_SIZE));
        let (data, n) = body_bytes(&scene(0, 0), DVec3::ZERO);
        assert_eq!((n, data.len() as u64), (0, BODIES_SIZE));
    }

    #[test]
    fn extra_degenerate_or_invalid_bodies_are_dropped() {
        assert_eq!(body_bytes(&scene(40, 0), DVec3::ZERO).1, MAX_BODIES as u32);
        let mut s = scene(1, 1);
        s.planets[0].world = DMat4::from_scale(DVec3::ZERO);
        s.stars[0].star.temperature = f32::NAN;
        assert_eq!(body_bytes(&s, DVec3::ZERO).1, 0);
        s.planets.push(PtPlanet {
            planet: PlanetParams {
                scale: 99.0,
                ..PlanetParams::new(PlanetKind::Moon, 2)
            },
            world: DMat4::IDENTITY,
            id: 0,
        });
        assert_eq!(body_bytes(&s, DVec3::ZERO).1, 0);
    }

    #[test]
    fn a_body_is_placed_relative_to_the_eye_with_its_radius_and_axes() {
        let mut s = scene(1, 0);
        s.planets[0].world = DMat4::from_translation(DVec3::new(10.0, 0.0, 5.0))
            * DMat4::from_rotation_z(std::f64::consts::FRAC_PI_2)
            * DMat4::from_scale(DVec3::splat(3.0));
        let (data, _) = body_bytes(&s, DVec3::new(1.0, 0.0, 0.0));
        let f: Vec<f32> = data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect();
        assert_eq!(&f[..4], &[9.0, 0.0, 5.0, 3.0]);
        // x axis turned onto +y, y axis onto -x.
        assert!(
            (f[5] - 1.0).abs() < 1e-6 && (f[8] + 1.0).abs() < 1e-6,
            "{f:?}"
        );
        assert_eq!(&f[16..19], &[3.0, 3.0, 3.0]);
    }

    #[test]
    fn a_planet_keeps_its_semi_axes_and_a_star_stays_round() {
        let stretch = DMat4::from_scale(DVec3::new(4.0, 2.0, 3.0));
        let mut s = scene(1, 1);
        s.planets[0].world = stretch;
        s.stars[0].world = stretch;
        let (data, n) = body_bytes(&s, DVec3::ZERO);
        assert_eq!(n, 2);
        let f: Vec<f32> = data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect();
        let block = VEC4S * 4;
        // The planet: its three lengths, the bounding radius in `centre.w`.
        assert_eq!(&f[16..19], &[4.0, 2.0, 3.0]);
        assert_eq!(f[3], 4.0);
        // The star: the first one everywhere.
        assert_eq!(&f[block + 16..block + 19], &[4.0, 4.0, 4.0]);
    }

    #[test]
    fn a_flattened_to_nothing_planet_is_dropped() {
        let mut s = scene(1, 0);
        s.planets[0].world = DMat4::from_scale(DVec3::new(2.0, 0.0, 2.0));
        assert_eq!(body_bytes(&s, DVec3::ZERO).1, 0);
    }
}
