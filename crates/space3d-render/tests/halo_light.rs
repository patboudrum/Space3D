//! A planet is lit by the first light of the scene (`halo_light.rs`): its night side (city
//! lights) follows that light, and the edge of the shadow another body casts on its halo is as
//! soft as the light is wide (`light_radius` in `eclipse`, `shaders/atmosphere.wgsl`).

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_render::{Camera, DrawLight, DrawObject, ViewportRenderer};
use space3d_spacekit::{LightKind, LightParams, PlanetKind, PlanetParams, lighting};

const RADIUS: f64 = 1.5;

fn centre() -> DVec3 {
    DVec3::new(0.0, RADIUS, 0.0)
}

fn key_dir() -> DVec3 {
    DVec3::from(lighting(&empty_world()).key_dir.map(f64::from))
}

/// A sun `degrees` across, towards `dir` (a light shines along its local `-Z`). It sends no light
/// of its own: the sky's key light is what lights the planet, from the direction of this one.
fn sun(dir: DVec3, degrees: f32) -> DrawLight {
    DrawLight {
        light: LightParams {
            size: degrees,
            intensity: 0.0,
            ..LightParams::new(LightKind::Sun)
        },
        world: DMat4::from_quat(DQuat::from_rotation_arc(DVec3::Z, dir.normalize())),
    }
}

fn planet(atmosphere: f32, ring: f32, radius: f64, at: DVec3) -> DrawObject {
    DrawObject {
        planet: Some(PlanetParams {
            atmosphere,
            clouds: 0.0,
            city_lights: 0.0,
            relief: 0.0,
            ring,
            ring_inner: 1.0,
            ring_outer: 2.0,
            ..PlanetParams::new(PlanetKind::Moon, 5)
        }),
        ..DrawObject::new(
            CUBE,
            DMat4::from_translation(at) * DMat4::from_scale(DVec3::splat(radius)),
        )
    }
}

fn camera() -> Camera {
    Camera {
        target: centre(),
        distance: 6.0,
        yaw: 0.0,
        pitch: 0.0,
        ..Camera::default()
    }
}

fn render(
    gpu: (&wgpu::Device, &wgpu::Queue),
    renderer: &mut ViewportRenderer,
    lights: &[DrawLight],
    objects: &[DrawObject],
) -> Vec<u8> {
    renderer.set_lights(lights);
    renderer.render(&camera(), objects);
    read_rgba(gpu.0, gpu.1, renderer.color_texture().expect("target"))
}

/// Light the halo adds over the sky on the pixels the bare bodies leave to the sky.
fn added(sky: &[u8], bare: &[Vec<u8>], halo: &[u8]) -> f64 {
    let mut sum = 0.0;
    for i in 0..W * H {
        let (x, y) = (i % W, i / W);
        if bare.iter().any(|b| pixel(b, x, y) != pixel(sky, x, y)) {
            continue;
        }
        sum += (0..3)
            .map(|k| f64::from(pixel(halo, x, y)[k].saturating_sub(pixel(sky, x, y)[k])))
            .sum::<f64>();
    }
    sum
}

macro_rules! gpu_or_skip {
    () => {{
        let Some(gpu) = device() else {
            eprintln!("no GPU adapter available; skipping");
            return;
        };
        gpu
    }};
}

/// City lights glow on the night side, the one the planet's light does not reach. Returns what
/// they add over the left and right halves of the disc (the same planet without them is the
/// reference, so the lit side's own shading cancels).
fn city_glow(
    gpu: (&wgpu::Device, &wgpu::Queue),
    renderer: &mut ViewportRenderer,
    lights: &[DrawLight],
) -> (f64, f64) {
    let with = |cities: f32| {
        let mut p = planet(0.0, 0.0, RADIUS, centre());
        p.planet = p.planet.map(|q| PlanetParams {
            kind: PlanetKind::Terrestrial,
            city_lights: cities,
            ..q
        });
        p
    };
    let off = render(gpu, renderer, lights, &[with(0.0)]);
    let on = render(gpu, renderer, lights, &[with(1.0)]);
    let half = |x0: u32| {
        let mut sum = 0.0;
        for y in H / 2 - 24..H / 2 + 24 {
            for x in x0..x0 + 28 {
                sum += f64::from(luma(pixel(&on, x, y))) - f64::from(luma(pixel(&off, x, y)));
            }
        }
        sum
    };
    (half(W / 2 - 30), half(W / 2 + 2))
}

#[test]
fn the_night_side_is_the_one_away_from_the_first_light_of_the_scene() {
    let gpu = gpu_or_skip!();
    let gpu = (&gpu.0, &gpu.1);
    let mut renderer = renderer_with_cube(gpu.0, gpu.1);
    let (left, right) = city_glow(gpu, &mut renderer, &[sun(DVec3::X, 1.0)]);
    eprintln!("sun on the right: cities glow {left} (left) / {right} (right)");
    assert!(left > 200.0, "cities light the night side: {left}");
    assert!(right < left * 0.3, "and not the day side: {right}");
    let (left, right) = city_glow(gpu, &mut renderer, &[sun(-DVec3::X, 1.0)]);
    eprintln!("sun on the left: cities glow {left} (left) / {right} (right)");
    assert!(right > 200.0, "cities light the night side: {right}");
    assert!(left < right * 0.3, "and not the day side: {left}");
}

/// Halo of the planet with a moon in the line to the light, the light being `degrees` across.
fn shaded_halo(
    gpu: (&wgpu::Device, &wgpu::Queue),
    renderer: &mut ViewportRenderer,
    degrees: f32,
) -> (f64, f64) {
    let l = key_dir();
    let lights = [sun(l, degrees)];
    let moon = planet(0.0, 0.0, 1.2, centre() + l * 10.0);
    let sky = render(gpu, renderer, &lights, &[]);
    let bare = [
        render(
            gpu,
            renderer,
            &lights,
            &[planet(0.0, 0.0, RADIUS, centre())],
        ),
        render(gpu, renderer, &lights, std::slice::from_ref(&moon)),
    ];
    let halo = planet(0.8, 0.0, RADIUS, centre());
    let alone = render(gpu, renderer, &lights, std::slice::from_ref(&halo));
    let with = render(gpu, renderer, &lights, &[halo, moon]);
    (added(&sky, &bare, &alone), added(&sky, &bare, &with))
}

#[test]
fn a_wider_light_softens_the_shadow_on_the_halo() {
    let gpu = gpu_or_skip!();
    let gpu = (&gpu.0, &gpu.1);
    let mut renderer = renderer_with_cube(gpu.0, gpu.1);
    let (alone, sharp) = shaded_halo(gpu, &mut renderer, 0.5);
    let (_, soft) = shaded_halo(gpu, &mut renderer, 20.0);
    eprintln!("halo {alone}: {sharp} behind a 0.5 degree sun, {soft} behind a 20 degree one");
    assert!(alone > 500.0, "the planet has a halo: {alone}");
    assert!(
        sharp < alone * 0.8,
        "a thin sun leaves the moon's shadow: {sharp}"
    );
    assert!(
        soft > sharp + alone * 0.08,
        "a wide sun lets light round the moon: {soft} / {sharp}"
    );
}
