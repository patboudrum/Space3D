//! What the glowing-planet tests share: a quadrature of the CPU surface, the floor scene and the
//! lamp that tells day from night.

use glam::{DMat4, DQuat, DVec3};
use space3d_pathtracer::{PtCamera, PtLight, PtObject, PtPlanet, PtScene};
use space3d_spacekit::{LightKind, PlanetKind, PlanetParams, planet_surface};

use super::{light, matte, mean, plane, top_camera};

pub const W: u32 = 32;
pub const H: u32 = 32;
pub const ALBEDO: f32 = 0.8;
/// The floor sits at the origin, facing up; the camera looks down at the patch around it.
pub const NORMAL: DVec3 = DVec3::Y;

/// The scene's main light as far as the settlements care: it only tells day from night. Its
/// strength is negligible, so it lights nothing else.
#[derive(Clone, Copy)]
pub enum Sun {
    /// No light: night everywhere.
    None,
    /// A sun whose light travels along this direction.
    Along(DVec3),
    /// A point lamp at this place.
    At(DVec3),
}

impl Sun {
    /// The lamp that stands for it in the scene.
    pub fn lamps(self) -> Vec<PtLight> {
        let strength = |l: &mut space3d_spacekit::LightParams| {
            l.intensity = 1e-4;
            l.size = 0.0;
        };
        match self {
            Self::None => vec![],
            Self::Along(dir) => vec![light(LightKind::Sun, DVec3::ZERO, dir, strength)],
            Self::At(at) => vec![light(LightKind::Point, at, DVec3::NEG_Y, strength)],
        }
    }

    /// Direction towards the light from `pos`, `None` without one.
    pub fn towards(self, pos: DVec3) -> Option<DVec3> {
        match self {
            Self::None => None,
            Self::Along(dir) => Some(-dir.normalize()),
            Self::At(at) => Some((at - pos).normalize()),
        }
    }
}

/// `city_glow`'s night factor (the shader's `smoothstep(-0.02, 0.12, n . l)`).
pub fn night(cos: f64) -> f64 {
    let t = ((cos + 0.02) / 0.14).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// A planet with cities on every kind of ground, no clouds, no air, no relief.
pub fn city_planet(seed: u64) -> PlanetParams {
    PlanetParams {
        clouds: 0.0,
        city_lights: 1.0,
        atmosphere: 0.0,
        relief: 0.0,
        ..PlanetParams::new(PlanetKind::Terrestrial, seed)
    }
}

/// Irradiance (per channel) at the origin from the settlements of `planet` placed by `world`
/// (translation x rotation x semi-axes), lit by `sun` (no light: night everywhere): the integral
/// of `L cos_receiver cos_source / d^2` over the surface the origin sees, by a latitude /
/// longitude grid of the unit sphere (`n` x `2n`) stretched by the ellipsoid's own area factor.
pub fn irradiance(planet: &PlanetParams, world: &DMat4, n: u32, sun: Sun) -> [f64; 3] {
    let m = glam::DMat3::from_mat4(*world);
    let m_inv_t = m.inverse().transpose();
    let det = m.determinant().abs();
    let mut sum = [0.0f64; 3];
    let (dt, dp) = (
        std::f64::consts::PI / f64::from(n),
        std::f64::consts::TAU / f64::from(2 * n),
    );
    for i in 0..n {
        let theta = (f64::from(i) + 0.5) * dt;
        for j in 0..2 * n {
            let phi = (f64::from(j) + 0.5) * dp;
            let u = DVec3::new(
                theta.sin() * phi.cos(),
                theta.cos(),
                theta.sin() * phi.sin(),
            );
            let pos = world.transform_point3(u);
            let normal = (m_inv_t * u).normalize();
            let to = -pos; // from the point to the receiver
            let dist = to.length();
            let l = to / dist;
            let (cos_source, cos_receiver) = (normal.dot(l), NORMAL.dot(-l));
            if cos_source <= 0.0 || cos_receiver <= 0.0 {
                continue;
            }
            let dark = sun.towards(pos).map_or(1.0, |l| night(normal.dot(l)));
            let city = f64::from(planet_surface(planet, u.as_vec3().to_array()).city) * dark;
            let area = det * (m_inv_t * u).length() * theta.sin() * dt * dp;
            for (k, glow) in [1.0, 0.72, 0.38].into_iter().enumerate() {
                sum[k] += 2.0 * glow * city * cos_receiver * cos_source / (dist * dist) * area;
            }
        }
    }
    sum
}

/// What the floor shows at the origin for an irradiance `e`: `albedo / pi * e`.
pub fn floor_radiance(e: [f64; 3]) -> [f64; 3] {
    e.map(|e| f64::from(ALBEDO) / std::f64::consts::PI * e)
}

/// A seed whose cities do light the origin from `world` (a coarse grid is enough to choose).
pub fn lit_seed(world: &DMat4, sun: Sun) -> PlanetParams {
    (1..60)
        .map(city_planet)
        .max_by(|a, b| {
            irradiance(a, world, 60, sun)[0].total_cmp(&irradiance(b, world, 60, sun)[0])
        })
        .expect("a seed")
}

/// A seed whose cities shine as much as possible on the floor although `sun` takes a third of
/// their light at least (so the day side is what the test measures).
pub fn night_seed(world: &DMat4, sun: Sun) -> PlanetParams {
    (1..120)
        .map(city_planet)
        .filter(|p| irradiance(p, world, 60, sun)[0] < 0.7 * irradiance(p, world, 60, Sun::None)[0])
        .max_by(|a, b| {
            irradiance(a, world, 60, sun)[0].total_cmp(&irradiance(b, world, 60, sun)[0])
        })
        .expect("a seed")
}

pub fn world(at: DVec3, turn: DQuat, semi: DVec3) -> DMat4 {
    DMat4::from_scale_rotation_translation(semi, turn, at)
}

pub fn floor_scene(planets: Vec<(PlanetParams, DMat4)>) -> PtScene {
    sunlit_scene(planets, Sun::None)
}

pub fn sunlit_scene(planets: Vec<(PlanetParams, DMat4)>, sun: Sun) -> PtScene {
    PtScene {
        lights: sun.lamps(),
        objects: vec![PtObject::new(plane(60.0), DMat4::IDENTITY, 1)],
        materials: vec![matte([ALBEDO; 3])],
        planets: planets
            .into_iter()
            .map(|(planet, world)| PtPlanet {
                planet,
                world,
                id: 0,
            })
            .collect(),
        ..PtScene::default()
    }
}

/// A narrow look straight down at the origin: the patch is under a degree of sky wide.
pub fn camera() -> PtCamera {
    top_camera(10.0, 4.0)
}

pub fn centre(image: &[[f32; 4]]) -> [f32; 3] {
    mean(image, W, 12, 12, 20, 20)
}

pub fn assert_close(got: [f32; 3], want: [f64; 3], tolerance: f64, what: &str) {
    eprintln!("{what}: got {got:?}, want {want:?}");
    assert!(
        want[0] > 0.002,
        "{what}: the reference is too dark: {want:?}"
    );
    for k in 0..3 {
        let g = f64::from(got[k]);
        assert!(
            (g - want[k]).abs() <= tolerance * want[k],
            "{what}, channel {k}: {g} vs {}",
            want[k]
        );
    }
}

/// Relative spread (standard deviation over mean, red channel) of the pixels of the patch.
pub fn spread(image: &[[f32; 4]]) -> f64 {
    let v: Vec<f64> = (8..24)
        .flat_map(|y| (8..24).map(move |x| (x, y)))
        .map(|(x, y)| f64::from(image[y * W as usize + x][0]))
        .collect();
    let m = v.iter().sum::<f64>() / v.len() as f64;
    let var = v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / v.len() as f64;
    var.sqrt() / m
}
