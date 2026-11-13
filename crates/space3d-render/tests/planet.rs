//! Headless GPU tests of procedural planets: they show up, differ by kind and seed, are
//! deterministic, and a gas giant on screen matches the CPU reference of its surface.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_render::{DrawObject, ViewportRenderer};
use space3d_spacekit::{PlanetKind, PlanetParams, lighting, planet_surface};

const RADIUS: f64 = 1.5;

/// A planet without atmosphere, clouds or city lights: just its surface.
fn bare(kind: PlanetKind, seed: u64) -> PlanetParams {
    PlanetParams {
        atmosphere: 0.0,
        clouds: 0.0,
        city_lights: 0.0,
        ..PlanetParams::new(kind, seed)
    }
}

fn setup() -> Option<(wgpu::Device, wgpu::Queue)> {
    let found = device();
    if found.is_none() {
        eprintln!("no GPU adapter available; skipping");
    }
    found
}

fn planet_object(planet: PlanetParams) -> DrawObject {
    DrawObject {
        planet: Some(planet),
        ..DrawObject::new(
            CUBE,
            // Resting on the grid, like a planet added by the editor.
            DMat4::from_translation(DVec3::new(0.0, RADIUS, 0.0))
                * DMat4::from_scale(DVec3::splat(RADIUS)),
        )
    }
}

fn planet_shot(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut ViewportRenderer,
    planet: PlanetParams,
) -> Vec<u8> {
    let image = shot(device, queue, renderer, &[planet_object(planet)]);
    if let Some(dir) = std::env::var_os("SPACE3D_PLANET_OUT") {
        let name = format!("{}-{}.ppm", planet.kind.id(), planet.seed);
        let mut ppm = format!("P6\n{W} {H}\n255\n").into_bytes();
        ppm.extend(image.chunks(4).flat_map(|p| p[..3].to_vec()));
        std::fs::write(std::path::Path::new(&dir).join(name), ppm).unwrap();
    }
    image
}

/// Pixels that are neither the clear colour nor the grid: those of the planet, roughly.
fn lit_pixels(img: &[u8]) -> usize {
    (0..W * H)
        .filter(|&i| luma(pixel(img, i % W, i / W)) > 45)
        .count()
}

#[test]
fn a_planet_is_drawn_and_does_not_need_its_mesh() {
    let Some((device, queue)) = setup() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let empty = shot(&device, &queue, &mut renderer, &[]);
    for kind in PlanetKind::ALL {
        let img = planet_shot(&device, &queue, &mut renderer, bare(kind, 5));
        assert!(
            changed_pixels(&empty, &img) > 1000,
            "{kind:?} covers a good part of the view"
        );
        assert!(lit_pixels(&img) > 600, "{kind:?} is lit");
    }
}

#[test]
fn kind_seed_and_settings_change_the_picture_and_it_is_deterministic() {
    let Some((device, queue)) = setup() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let mut look = |planet| planet_shot(&device, &queue, &mut renderer, planet);
    let earth = bare(PlanetKind::Terrestrial, 5);
    let a = look(earth);
    assert_eq!(
        changed_pixels(&a, &look(earth)),
        0,
        "same planet, same bits"
    );
    let other_seed = look(PlanetParams { seed: 6, ..earth });
    assert!(changed_pixels(&a, &other_seed) > 500, "another seed");
    let dry = look(PlanetParams {
        coverage: 0.0,
        ..earth
    });
    assert!(changed_pixels(&a, &dry) > 500, "fewer oceans");
    let gas = look(bare(PlanetKind::Gas, 5));
    let ice = look(bare(PlanetKind::Ice, 5));
    assert!(changed_pixels(&a, &gas) > 1000 && changed_pixels(&gas, &ice) > 1000);
    let red = PlanetParams {
        palette: [[0.9, 0.1, 0.1]; 3],
        ..bare(PlanetKind::Gas, 5)
    };
    let img = look(red);
    let centre = pixel(&img, W / 2, H / 2);
    assert!(
        centre[0] > centre[1].saturating_mul(2) && centre[0] > centre[2].saturating_mul(2),
        "an all-red palette gives a red planet: {centre:?}"
    );
}

#[test]
fn a_planet_can_be_selected_and_still_draws() {
    let Some((device, queue)) = setup() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let planet = bare(PlanetKind::Ice, 2);
    let plain = shot(&device, &queue, &mut renderer, &[planet_object(planet)]);
    let selected = DrawObject {
        selected: true,
        ..planet_object(planet)
    };
    let img = shot(&device, &queue, &mut renderer, &[selected]);
    assert!(count_orange(&img) > count_orange(&plain) + 50, "outline");
}

fn srgb(linear: f32) -> f32 {
    let l = linear.clamp(0.0, 1.0);
    255.0
        * if l <= 0.003_130_8 {
            12.92 * l
        } else {
            1.055 * l.powf(1.0 / 2.4) - 0.055
        }
}

#[test]
fn a_gas_giant_on_screen_matches_the_cpu_reference() {
    let Some((device, queue)) = setup() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let planet = bare(PlanetKind::Gas, 11);
    let img = planet_shot(&device, &queue, &mut renderer, planet);
    let light = lighting(&empty_world());
    let camera = space3d_render::Camera::default();
    let (right, up, forward) = camera.basis();
    // Eye relative to the planet's centre.
    let eye = (camera.eye() - DVec3::new(0.0, RADIUS, 0.0)).as_vec3();
    let tan = (camera.fov_y * 0.5).tan() as f32;
    let aspect = W as f32 / H as f32;
    let (mut worst, mut checked) = (0.0f32, 0);
    for y in (6..H).step_by(6) {
        for x in (6..W).step_by(6) {
            let nx = (x as f32 + 0.5) / W as f32 * 2.0 - 1.0;
            let ny = 1.0 - (y as f32 + 0.5) / H as f32 * 2.0;
            let ray = (forward + right * (nx * tan * aspect) + up * (ny * tan)).normalize();
            // Ray / sphere of radius RADIUS at the origin.
            let b = eye.dot(ray);
            let disc = b * b - (eye.length_squared() - (RADIUS * RADIUS) as f32);
            if disc < 0.05 {
                continue; // misses or grazes the planet
            }
            let hit = eye + ray * (-b - disc.sqrt());
            let n = hit.normalize();
            let surface = planet_surface(&planet, n.to_array());
            let ndl = n.dot(glam::Vec3::from(light.key_dir)).max(0.0);
            let amb = |k: usize| {
                let t = n.y * 0.5 + 0.5;
                light.ambient_down[k] * (1.0 - t) + light.ambient_up[k] * t
            };
            let half = (glam::Vec3::from(light.key_dir) - ray).normalize();
            let rough = surface.roughness;
            let shininess = (2.0 / rough.powi(4) - 2.0).clamp(1.0, 512.0);
            let highlight = n.dot(half).max(0.0).powf(shininess) * (shininess + 8.0) / 25.13 * ndl;
            let got = pixel(&img, x, y);
            for (k, &a) in surface.albedo.iter().enumerate() {
                let lit = a * (amb(k) + ndl * light.key_color[k])
                    + 0.04 * (amb(k) * 0.6 + highlight * light.key_color[k]);
                worst = worst.max((srgb(lit) - f32::from(got[k])).abs());
            }
            checked += 1;
        }
    }
    assert!(checked > 30, "only {checked} samples on the planet");
    assert!(worst < 6.0, "GPU and CPU planets differ by {worst}/255");
}
