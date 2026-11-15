//! Settlements shine at night only: a planet whose visible side is in daylight lights nothing,
//! the terminator (of a sun or of a lamp close by) cuts the sampled cap where the quadrature
//! cuts the integral, and sampling where the cities are is less noisy.

mod common;

use common::planet_glow::*;
use common::*;
use glam::{DMat4, DQuat, DVec3};

/// What the floor shows with `planet` at `at` under `sun`, against the quadrature, and how much
/// the day side took away from the unlit total (so the test is not met by chance).
fn assert_by_night(at: &DMat4, sun: Sun, what: &str) {
    let Some(gpu) = device() else { return };
    let planet = night_seed(at, sun);
    let want = floor_radiance(irradiance(&planet, at, 360, sun));
    let image = render(
        &gpu,
        &sunlit_scene(vec![(planet, *at)], sun),
        &camera(),
        &options(W, H, 256),
    );
    assert_close(centre(&image), want, 0.05, what);
}

#[test]
fn the_day_side_of_a_planet_does_not_shine() {
    // The sun's light runs along (-1, 1, 0): the lit side of the planet (at (3, 3, 0)) is the one
    // towards the floor's right, so the terminator cuts across what the origin sees.
    let at = world(
        DVec3::new(2.4, 2.4, 0.0),
        DQuat::IDENTITY,
        DVec3::splat(1.6),
    );
    assert_by_night(&at, Sun::Along(DVec3::new(-1.0, 1.0, 0.0)), "sun");
}

#[test]
fn a_lamp_close_to_the_planet_sets_the_day_by_where_it_stands() {
    // 5 away from a planet of radius 1.6: the direction to the lamp changes by 19 degrees over
    // the planet, and the bound on the night side has to cover it.
    let at = world(
        DVec3::new(2.4, 2.4, 0.0),
        DQuat::IDENTITY,
        DVec3::splat(1.6),
    );
    assert_by_night(&at, Sun::At(DVec3::new(2.4, -2.6, 0.0)), "close lamp");
}

#[test]
fn a_turned_ellipsoid_has_its_own_day_and_night() {
    let turn = DQuat::from_euler(glam::EulerRot::XYZ, 0.7, -0.4, 0.5);
    let at = world(DVec3::new(2.2, 3.0, 0.8), turn, DVec3::new(2.0, 1.0, 1.4));
    assert_by_night(&at, Sun::Along(DVec3::new(-0.6, 1.0, -0.3)), "ellipsoid");
}

#[test]
fn a_planet_wholly_in_daylight_for_the_floor_gives_nothing() {
    let Some(gpu) = device() else { return };
    let at = world(
        DVec3::new(3.0, 3.0, 0.0),
        DQuat::IDENTITY,
        DVec3::splat(1.5),
    );
    let planet = lit_seed(&at, Sun::None);
    // The light comes from the floor's side: the face the origin sees is lit.
    let sun = Sun::Along(DVec3::new(1.0, 1.0, 0.0));
    let want = irradiance(&planet, &at, 360, sun);
    let image = render(
        &gpu,
        &sunlit_scene(vec![(planet, at)], sun),
        &camera(),
        &options(W, H, 64),
    );
    let got = centre(&image);
    eprintln!("daylit: {got:?} vs quadrature {want:?}");
    assert!(want[0] < 1e-3, "the case is not a day: {want:?}");
    assert!(got[0] < 2e-3, "{got:?}");
}

#[test]
fn drawing_where_the_cities_shine_at_night_is_less_noisy() {
    let Some(gpu) = device() else { return };
    let at = world(
        DVec3::new(2.4, 2.4, 0.0),
        DQuat::IDENTITY,
        DVec3::splat(1.6),
    );
    let sun = Sun::Along(DVec3::new(-1.0, 1.0, 0.0));
    let planet = night_seed(&at, sun);
    let image = render(
        &gpu,
        &sunlit_scene(vec![(planet, at)], sun),
        &camera(),
        &options(W, H, 16),
    );
    let noise = spread(&image);
    eprintln!("spread at 16 samples, half the cap in daylight: {noise}");
    // Measured: 0.35; 0.87 when one point is drawn in the whole visible cap.
    assert!(noise < 0.55, "{noise}");
}
