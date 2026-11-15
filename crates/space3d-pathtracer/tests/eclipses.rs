//! Another body between the light and a planet's atmosphere shades its halo (an eclipse), with
//! a penumbra as wide as the light's disc makes it (`shadow_casters` / `eclipse` in
//! `shaders/pathtrace_atmo.wgsl`). The halo itself is checked against a CPU integration in
//! `atmosphere.rs`; here the same scene is rendered with and without the occluder.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_pathtracer::{PtCamera, PtLight, PtPlanet, PtScene, PtStar};
use space3d_spacekit::{LightKind, PlanetKind, PlanetParams, StarKind, StarParams};

const W: u32 = 64;
const H: u32 = 64;
/// Pixels of the image per world unit at the planet (eye at 6, fov 30 degrees).
const PIXELS_PER_UNIT: f64 = 19.9;

fn camera() -> PtCamera {
    PtCamera::look_at(
        DVec3::new(0.0, 0.0, 6.0),
        DVec3::ZERO,
        DVec3::Y,
        30f64.to_radians(),
    )
}

/// A planet of radius 1 at the origin with an atmosphere (the one that is shaded).
fn world() -> PtPlanet {
    PtPlanet {
        planet: PlanetParams {
            atmosphere: 1.0,
            clouds: 0.0,
            city_lights: 0.0,
            relief: 0.0,
            ..PlanetParams::new(PlanetKind::Moon, 5)
        },
        world: DMat4::IDENTITY,
        id: 0,
    }
}

/// A bare ball (no air of its own, so it only casts a shadow) of radius `r` at `at`.
fn ball(at: DVec3, r: f64) -> PtPlanet {
    PtPlanet {
        planet: PlanetParams {
            atmosphere: 0.0,
            ..PlanetParams::new(PlanetKind::Moon, 9)
        },
        world: DMat4::from_translation(at) * DMat4::from_scale(DVec3::splat(r)),
        id: 0,
    }
}

fn sun() -> PtLight {
    light(LightKind::Sun, DVec3::ZERO, DVec3::X, |l| {
        l.intensity = 1.0;
        l.size = 0.0;
    })
}

fn scene_with(occluders: Vec<PtPlanet>) -> PtScene {
    let mut planets = vec![world()];
    planets.extend(occluders);
    PtScene {
        planets,
        lights: vec![sun()],
        ..PtScene::default()
    }
}

/// A star of radius 2 at distance 40 on the left (an angular radius of 0.05) as the only light.
fn star_scene(occluders: Vec<PtPlanet>) -> PtScene {
    let mut s = scene_with(occluders);
    s.lights.clear();
    let star = StarParams {
        intensity: 1.0,
        granulation: 0.0,
        ..StarParams::new(StarKind::Sun, 3)
    };
    s.stars = vec![PtStar {
        star,
        world: DMat4::from_translation(DVec3::new(-40.0, 0.0, 0.0))
            * DMat4::from_scale(DVec3::splat(2.0)),
        id: 0,
    }];
    s
}

/// Whether the pixel looks at the halo: its ray misses the planet and the ground-hugging
/// grazing rays, but crosses the shell (1.2 for the strongest atmosphere).
fn in_halo(c: &PtCamera, x: u32, y: u32) -> bool {
    let tan = (c.fov_y * 0.5).tan();
    let nx = (f64::from(x) + 0.5) / f64::from(W) * 2.0 - 1.0;
    let ny = 1.0 - (f64::from(y) + 0.5) / f64::from(H) * 2.0;
    let d = (c.forward + c.right * (nx * tan) + c.up * (ny * tan)).normalize();
    let miss = (c.eye + d * -c.eye.dot(d)).length();
    (1.05..1.19).contains(&miss)
}

/// The green channel summed over the halo pixels of the rows `rows`.
fn halo_sum(image: &[[f32; 4]], rows: std::ops::Range<u32>) -> f64 {
    let c = camera();
    let mut sum = 0.0;
    for y in rows {
        for x in 0..W {
            if in_halo(&c, x, y) {
                sum += f64::from(image[(y * W + x) as usize][1]);
            }
        }
    }
    sum
}

fn render_scene(gpu: &(wgpu::Device, wgpu::Queue), s: &PtScene) -> Vec<[f32; 4]> {
    render(gpu, s, &camera(), &options(W, H, 4))
}

#[test]
fn a_body_covering_the_light_darkens_the_whole_halo() {
    let Some(gpu) = device() else { return };
    let free = render_scene(&gpu, &scene_with(vec![]));
    // A big ball a few units towards the sun, out of the picture: the planet is in its umbra.
    let eclipsed = render_scene(
        &gpu,
        &scene_with(vec![ball(DVec3::new(-8.0, 0.0, 0.0), 3.0)]),
    );
    let (before, after) = (halo_sum(&free, 0..H), halo_sum(&eclipsed, 0..H));
    eprintln!("halo {before:.2} -> {after:.2}");
    assert!(
        before > 5.0,
        "the halo is not there to begin with: {before}"
    );
    assert!(
        after < 0.02 * before,
        "the umbra lets light through: {after}"
    );
    dump("p7.1d-eclipse", &eclipsed, W);
}

#[test]
fn the_shadow_covers_only_the_part_of_the_halo_behind_the_occluder() {
    let Some(gpu) = device() else { return };
    // A ball whose lower edge grazes the equator: it shades the northern half of the halo.
    let free = render_scene(&gpu, &scene_with(vec![]));
    let half = render_scene(
        &gpu,
        &scene_with(vec![ball(DVec3::new(-10.0, 5.0, 0.0), 5.0)]),
    );
    let (top, bottom) = (0..H / 2 - 4, H / 2 + 4..H);
    let (t0, t1) = (halo_sum(&free, top.clone()), halo_sum(&half, top));
    let (b0, b1) = (halo_sum(&free, bottom.clone()), halo_sum(&half, bottom));
    eprintln!("north {t0:.2} -> {t1:.2}, south {b0:.2} -> {b1:.2}");
    assert!(t0 > 2.0 && b0 > 2.0);
    assert!(
        t1 < 0.05 * t0,
        "the northern halo is not shaded: {t1} of {t0}"
    );
    assert!(
        (b1 - b0).abs() < 0.03 * b0,
        "the southern halo changed: {b1} vs {b0}"
    );
}

#[test]
fn a_body_on_the_far_side_or_off_to_the_side_casts_no_shadow() {
    let Some(gpu) = device() else { return };
    let free = halo_sum(&render_scene(&gpu, &scene_with(vec![])), 0..H);
    // Behind the planet (the light is on the other side), and well off the light's line.
    for at in [DVec3::new(9.0, 0.0, 0.0), DVec3::new(-8.0, 12.0, 0.0)] {
        let s = scene_with(vec![ball(at, 3.0)]);
        let with = halo_sum(&render_scene(&gpu, &s), 0..H);
        assert!(
            (with - free).abs() < 0.01 * free,
            "a ball at {at} shades the halo: {with} vs {free}"
        );
    }
}

/// How many rows the shadow's edge spans: the rows where the share of the light that survives
/// lies between a tenth and nine tenths.
fn edge_rows(free: &[[f32; 4]], shaded: &[[f32; 4]]) -> usize {
    let rows: Vec<(f64, f64)> = (0..H)
        .map(|y| (halo_sum(free, y..y + 1), halo_sum(shaded, y..y + 1)))
        .collect();
    // Rows with a halo worth the name (a star's light is faint: compare to the brightest row).
    let floor = 0.1 * rows.iter().map(|r| r.0).fold(0.0, f64::max);
    rows.iter()
        .filter(|&&(a, b)| a > floor && (0.1..0.9).contains(&(b / a)))
        .count()
}

#[test]
fn the_penumbra_is_as_wide_as_the_light_makes_it() {
    let Some(gpu) = device() else { return };
    // The same occluder, edge on the equator: sharp for a sun, a ramp for a star of angular
    // radius 0.05 seen across about 9 units (half-width 0.45, about 14 pixels for the 10-90 % span).
    let occluder = || vec![ball(DVec3::new(-10.0, 5.0, 0.0), 5.0)];
    let sharp = edge_rows(
        &render_scene(&gpu, &scene_with(vec![])),
        &render_scene(&gpu, &scene_with(occluder())),
    );
    let soft = edge_rows(
        &render_scene(&gpu, &star_scene(vec![])),
        &render_scene(&gpu, &star_scene(occluder())),
    );
    eprintln!("edge: {sharp} rows for a sun, {soft} for a star");
    let expected = 0.8 * 2.0 * 0.05 * 9.0 * PIXELS_PER_UNIT;
    assert!(sharp <= 3, "the sun's shadow is blurred: {sharp} rows");
    assert!(
        (0.5 * expected..1.5 * expected).contains(&(soft as f64)),
        "penumbra of {soft} rows, expected about {expected:.0}"
    );
}

/// The picture of the docs: `SPACE3D_PT_DUMP=$PWD/docs/screenshots cargo test -p
/// space3d-pathtracer --test eclipses demo_eclipse -- --ignored` writes `p7.1d-eclipse-demo.png`:
/// a moon passing in front of the sun as a world sees it, its halo cut by the moon's shadow.
#[test]
#[ignore = "writes an image"]
fn demo_eclipse() {
    let Some(gpu) = device() else { return };
    let mut s = star_scene(vec![ball(DVec3::new(-3.4, 0.9, 0.0), 0.9)]);
    s.planets[0].planet = PlanetParams {
        atmosphere: 0.9,
        ..PlanetParams::new(PlanetKind::Terrestrial, 21)
    };
    let c = PtCamera::look_at(
        DVec3::new(-1.2, 0.3, 7.0),
        DVec3::new(-1.2, 0.3, 0.0),
        DVec3::Y,
        40f64.to_radians(),
    );
    let image = render(&gpu, &s, &c, &options(960, 540, 192));
    dump("p7.1d-eclipse-demo", &image, 960);
}
