//! Settlements as lights: a planet with city lights lights a floor near it, the way the integral
//! of its night-side glow over the cap the floor sees says (a quadrature of the CPU surface of
//! `space3d-spacekit`), whatever its shape or how many such planets there are, and geometry in
//! the way blocks it.

mod common;

use common::planet_glow::*;
use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_pathtracer::PtObject;
use space3d_spacekit::{PlanetKind, PlanetParams};

#[test]
fn a_planet_with_cities_lights_the_floor_like_the_integral_of_its_glow() {
    let Some(gpu) = device() else { return };
    let at = world(
        DVec3::new(3.0, 3.0, 0.0),
        DQuat::IDENTITY,
        DVec3::splat(1.5),
    );
    let planet = lit_seed(&at, Sun::None);
    let want = floor_radiance(irradiance(&planet, &at, 360, Sun::None));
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
    let planet = lit_seed(&at, Sun::None);
    let want = floor_radiance(irradiance(&planet, &at, 360, Sun::None));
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
    let (pa, pb) = (lit_seed(&a, Sun::None), lit_seed(&b, Sun::None));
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
    let (ea, eb) = (
        irradiance(&pa, &a, 360, Sun::None),
        irradiance(&pb, &b, 360, Sun::None),
    );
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
    let planet = lit_seed(&at, Sun::None);
    let want = floor_radiance(irradiance(&planet, &at, 360, Sun::None));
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

#[test]
fn sampling_the_glow_is_less_noisy_than_waiting_for_a_bounce_to_find_it() {
    let Some(gpu) = device() else { return };
    let at = world(
        DVec3::new(3.0, 3.0, 0.0),
        DQuat::IDENTITY,
        DVec3::splat(1.5),
    );
    let planet = lit_seed(&at, Sun::None);
    let image = render(
        &gpu,
        &floor_scene(vec![(planet, at)]),
        &camera(),
        &options(W, H, 16),
    );
    let noise = spread(&image);
    eprintln!("spread at 16 samples: {noise}");
    // Measured: 0.42 with candidates, 0.77 with one point drawn by area, 1.90 by bounces alone.
    assert!(noise < 0.6, "{noise}");
}
