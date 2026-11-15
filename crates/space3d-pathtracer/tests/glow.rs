//! Settlements as lights: a planet with city lights lights a floor near it, the way the integral
//! of its night-side glow over the cap the floor sees says (a quadrature of the CPU surface of
//! `space3d-spacekit`), whatever its shape or how many such planets there are, and geometry in
//! the way blocks it.

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_pathtracer::{PtCamera, PtObject, PtPlanet, PtScene};
use space3d_spacekit::{PlanetKind, PlanetParams, planet_surface};

const W: u32 = 32;
const H: u32 = 32;
const ALBEDO: f32 = 0.8;
/// The floor sits at the origin, facing up; the camera looks down at the patch around it.
const NORMAL: DVec3 = DVec3::Y;

/// A planet with cities on every kind of ground, no clouds, no air, no relief.
fn city_planet(seed: u64) -> PlanetParams {
    PlanetParams {
        clouds: 0.0,
        city_lights: 1.0,
        atmosphere: 0.0,
        relief: 0.0,
        ..PlanetParams::new(PlanetKind::Terrestrial, seed)
    }
}

/// Irradiance (per channel) at the origin from the settlements of `planet` placed by `world`
/// (translation x rotation x semi-axes), no light in the scene (so night everywhere): the integral
/// of `L cos_receiver cos_source / d^2` over the surface the origin sees, by a latitude /
/// longitude grid of the unit sphere (`n` x `2n`) stretched by the ellipsoid's own area factor.
fn irradiance(planet: &PlanetParams, world: &DMat4, n: u32) -> [f64; 3] {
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
            let city = f64::from(planet_surface(planet, u.as_vec3().to_array()).city);
            let area = det * (m_inv_t * u).length() * theta.sin() * dt * dp;
            for (k, glow) in [1.0, 0.72, 0.38].into_iter().enumerate() {
                sum[k] += 2.0 * glow * city * cos_receiver * cos_source / (dist * dist) * area;
            }
        }
    }
    sum
}

/// What the floor shows at the origin for an irradiance `e`: `albedo / pi * e`.
fn floor_radiance(e: [f64; 3]) -> [f64; 3] {
    e.map(|e| f64::from(ALBEDO) / std::f64::consts::PI * e)
}

/// A seed whose cities do light the origin from `world` (a coarse grid is enough to choose).
fn lit_seed(world: &DMat4) -> PlanetParams {
    (1..60)
        .map(city_planet)
        .max_by(|a, b| irradiance(a, world, 60)[0].total_cmp(&irradiance(b, world, 60)[0]))
        .expect("a seed")
}

fn world(at: DVec3, turn: DQuat, semi: DVec3) -> DMat4 {
    DMat4::from_scale_rotation_translation(semi, turn, at)
}

fn floor_scene(planets: Vec<(PlanetParams, DMat4)>) -> PtScene {
    PtScene {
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
fn camera() -> PtCamera {
    top_camera(10.0, 4.0)
}

fn centre(image: &[[f32; 4]]) -> [f32; 3] {
    mean(image, W, 12, 12, 20, 20)
}

fn assert_close(got: [f32; 3], want: [f64; 3], tolerance: f64, what: &str) {
    eprintln!("{what}: got {got:?}, want {want:?}");
    assert!(
        want[0] > 0.005,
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

#[test]
fn a_planet_with_cities_lights_the_floor_like_the_integral_of_its_glow() {
    let Some(gpu) = device() else { return };
    let at = world(
        DVec3::new(3.0, 3.0, 0.0),
        DQuat::IDENTITY,
        DVec3::splat(1.5),
    );
    let planet = lit_seed(&at);
    let want = floor_radiance(irradiance(&planet, &at, 360));
    let image = render(
        &gpu,
        &floor_scene(vec![(planet, at)]),
        &camera(),
        &options(W, H, 256),
    );
    dump("glow_sphere", &image, W);
    assert_close(centre(&image), want, 0.05, "sphere");
}

#[test]
fn a_turned_ellipsoid_lights_it_by_its_own_shape() {
    let Some(gpu) = device() else { return };
    let turn = DQuat::from_euler(glam::EulerRot::XYZ, 0.7, -0.4, 0.5);
    let at = world(DVec3::new(2.2, 3.0, 0.8), turn, DVec3::new(2.0, 1.0, 1.4));
    let planet = lit_seed(&at);
    let want = floor_radiance(irradiance(&planet, &at, 360));
    let image = render(
        &gpu,
        &floor_scene(vec![(planet, at)]),
        &camera(),
        &options(W, H, 256),
    );
    assert_close(centre(&image), want, 0.05, "ellipsoid");
}

#[test]
fn several_planets_add_up_and_the_ones_without_settlements_do_not_count() {
    let Some(gpu) = device() else { return };
    let a = world(
        DVec3::new(3.0, 3.0, 0.0),
        DQuat::IDENTITY,
        DVec3::splat(1.5),
    );
    let b = world(
        DVec3::new(-2.0, 4.0, 3.0),
        DQuat::IDENTITY,
        DVec3::splat(1.0),
    );
    let (pa, pb) = (lit_seed(&a), lit_seed(&b));
    // Dark neighbours: no city lights, and a gas giant: neither shines, neither is picked.
    let dark = PlanetParams {
        city_lights: 0.0,
        ..city_planet(5)
    };
    let gas = PlanetParams::new(PlanetKind::Gas, 3);
    let c = world(
        DVec3::new(0.0, 3.0, -4.0),
        DQuat::IDENTITY,
        DVec3::splat(1.0),
    );
    let d = world(
        DVec3::new(-3.0, 3.0, -3.0),
        DQuat::IDENTITY,
        DVec3::splat(1.0),
    );
    let (ea, eb) = (irradiance(&pa, &a, 360), irradiance(&pb, &b, 360));
    let want = floor_radiance([0, 1, 2].map(|k| ea[k] + eb[k]));
    let scene = floor_scene(vec![(pa, a), (dark, c), (pb, b), (gas, d)]);
    let image = render(&gpu, &scene, &camera(), &options(W, H, 256));
    assert_close(centre(&image), want, 0.06, "two glowing planets");
    // Alone, the first one gives its own share: the sum is not a coincidence.
    let alone = render(
        &gpu,
        &floor_scene(vec![(pa, a)]),
        &camera(),
        &options(W, H, 256),
    );
    let only = floor_radiance(ea);
    assert_close(centre(&alone), only, 0.05, "the first one alone");
    assert!(
        f64::from(centre(&image)[0]) > 1.1 * f64::from(centre(&alone)[0]),
        "the second planet adds nothing"
    );
}

#[test]
fn a_wall_between_the_planet_and_the_floor_hides_the_glow() {
    let Some(gpu) = device() else { return };
    let at = world(
        DVec3::new(3.0, 3.0, 0.0),
        DQuat::IDENTITY,
        DVec3::splat(1.5),
    );
    let planet = lit_seed(&at);
    let want = floor_radiance(irradiance(&planet, &at, 360));
    let mut scene = floor_scene(vec![(planet, at)]);
    // A black wall at x = 1.5, tall and wide enough to hide the whole planet from the origin
    // (the camera's patch is 0.35 wide, nowhere near it).
    scene.objects.push(PtObject::new(
        plane(40.0),
        DMat4::from_rotation_translation(
            DQuat::from_rotation_z(std::f64::consts::FRAC_PI_2),
            DVec3::new(1.5, 0.0, 0.0),
        ),
        2,
    ));
    scene.materials.push(matte([0.0; 3]));
    let image = render(&gpu, &scene, &camera(), &options(W, H, 128));
    let got = centre(&image);
    assert!(
        f64::from(got[0]) < 0.03 * want[0],
        "{got:?} vs unblocked {want:?}"
    );
}

/// Relative spread (standard deviation over mean, red channel) of the pixels of the patch.
fn spread(image: &[[f32; 4]]) -> f64 {
    let v: Vec<f64> = (8..24)
        .flat_map(|y| (8..24).map(move |x| (x, y)))
        .map(|(x, y)| f64::from(image[y * W as usize + x][0]))
        .collect();
    let m = v.iter().sum::<f64>() / v.len() as f64;
    let var = v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / v.len() as f64;
    var.sqrt() / m
}

#[test]
fn sampling_the_glow_is_less_noisy_than_waiting_for_a_bounce_to_find_it() {
    let Some(gpu) = device() else { return };
    let at = world(
        DVec3::new(3.0, 3.0, 0.0),
        DQuat::IDENTITY,
        DVec3::splat(1.5),
    );
    let planet = lit_seed(&at);
    let image = render(
        &gpu,
        &floor_scene(vec![(planet, at)]),
        &camera(),
        &options(W, H, 16),
    );
    let noise = spread(&image);
    eprintln!("spread at 16 samples: {noise}");
    // Measured: 0.77 sampled, 1.90 by bounces alone.
    assert!(noise < 1.2, "{noise}");
}
