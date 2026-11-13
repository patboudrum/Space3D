//! Headless GPU tests of the world: the sky behind the scene and the light it casts.

mod common;

use common::*;
use glam::DVec3;
use space3d_render::{Camera, ViewportRenderer};
use space3d_spacekit::{WorldParams, nebula_color};

/// Looks up at the sky from high above the grid, so only the world is in view.
fn sky_camera() -> Camera {
    Camera {
        target: DVec3::new(0.0, 500.0, 0.0),
        distance: 7.0,
        pitch: -0.5,
        yaw: 0.9,
        ..Camera::default()
    }
}

fn setup() -> Option<(wgpu::Device, wgpu::Queue)> {
    let found = device();
    if found.is_none() {
        eprintln!("no GPU adapter available; skipping");
    }
    found
}

fn sky_shot(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut ViewportRenderer,
    world: &WorldParams,
) -> Vec<u8> {
    renderer.set_world(world);
    renderer.render(&sky_camera(), &[]);
    read_rgba(device, queue, renderer.color_texture().expect("target"))
}

fn plain_renderer(device: &wgpu::Device, queue: &wgpu::Queue) -> ViewportRenderer {
    let mut renderer = ViewportRenderer::new(device, queue);
    renderer.resize([W, H]);
    renderer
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

fn bright_pixels(img: &[u8]) -> usize {
    (0..W * H)
        .filter(|&i| luma(pixel(img, i % W, i / W)) > 90)
        .count()
}

#[test]
fn an_empty_world_is_a_plain_dark_background() {
    let Some((device, queue)) = setup() else {
        return;
    };
    let mut renderer = plain_renderer(&device, &queue);
    let img = sky_shot(&device, &queue, &mut renderer, &empty_world());
    let first = pixel(&img, 0, 0);
    assert!(
        (0..W * H).all(|i| pixel(&img, i % W, i / W) == first),
        "no stars and no nebula should leave one colour"
    );
    assert!(first[..3].iter().all(|&c| c < 40), "{first:?}");
}

#[test]
fn the_nebula_on_screen_matches_the_cpu_reference() {
    let Some((device, queue)) = setup() else {
        return;
    };
    let world = WorldParams {
        star_density: 0.0,
        nebula_amount: 1.0,
        nebula_glow: 1.0,
        ..WorldParams::default()
    };
    let mut renderer = plain_renderer(&device, &queue);
    let img = sky_shot(&device, &queue, &mut renderer, &world);
    let camera = sky_camera();
    let (right, up, forward) = camera.basis();
    let tan = (camera.fov_y * 0.5).tan() as f32;
    let aspect = W as f32 / H as f32;
    let mut worst = 0.0f32;
    let mut lit = 0;
    for y in (4..H).step_by(12) {
        for x in (4..W).step_by(12) {
            let nx = (x as f32 + 0.5) / W as f32 * 2.0 - 1.0;
            let ny = 1.0 - (y as f32 + 0.5) / H as f32 * 2.0;
            let d = forward + right * (nx * tan * aspect) + up * (ny * tan);
            let d = d.normalize().to_array();
            let cpu = nebula_color(&world, d);
            let got = pixel(&img, x, y);
            for (c, base) in [0.0056, 0.0065, 0.0098].into_iter().enumerate() {
                worst = worst.max((srgb(cpu[c] + base) - f32::from(got[c])).abs());
            }
            lit += usize::from(luma(got) > 60);
        }
    }
    assert!(
        lit > 10,
        "the nebula should be visible, {lit} bright samples"
    );
    assert!(worst < 8.0, "GPU and CPU nebulae differ by {worst}/255");
}

#[test]
fn stars_follow_density_and_brightness_and_the_seed() {
    let Some((device, queue)) = setup() else {
        return;
    };
    let mut renderer = plain_renderer(&device, &queue);
    let stars = |density: f32, brightness: f32, seed: u64| WorldParams {
        star_density: density,
        star_brightness: brightness,
        seed,
        ..empty_world()
    };
    let mut shot_of = |w: &WorldParams| sky_shot(&device, &queue, &mut renderer, w);
    let none = shot_of(&stars(0.0, 1.0, 1));
    let some = shot_of(&stars(1.0, 1.0, 1));
    let again = shot_of(&stars(1.0, 1.0, 1));
    let other = shot_of(&stars(1.0, 1.0, 2));
    let dim = shot_of(&stars(1.0, 0.1, 1));
    assert_eq!(changed_pixels(&some, &again), 0, "the sky is deterministic");
    assert!(changed_pixels(&none, &some) > 20, "stars appear");
    assert!(
        changed_pixels(&some, &other) > 20,
        "another seed moves them"
    );
    assert!(
        bright_pixels(&some) > bright_pixels(&dim),
        "brightness scales the stars"
    );
    let half = shot_of(&stars(0.5, 1.0, 1));
    assert!(
        changed_pixels(&none, &half) < changed_pixels(&none, &some),
        "fewer stars at lower density"
    );
}

#[test]
fn the_palette_colours_the_sky() {
    let Some((device, queue)) = setup() else {
        return;
    };
    let mut renderer = plain_renderer(&device, &queue);
    let tinted = |colour: [f32; 3]| WorldParams {
        star_density: 0.0,
        nebula_amount: 1.0,
        palette: [colour; 3],
        ..WorldParams::default()
    };
    let red = sky_shot(&device, &queue, &mut renderer, &tinted([1.0, 0.0, 0.0]));
    let blue = sky_shot(&device, &queue, &mut renderer, &tinted([0.0, 0.0, 1.0]));
    let sum = |img: &[u8], c: usize| {
        (0..W * H)
            .map(|i| u32::from(pixel(img, i % W, i / W)[c]))
            .sum::<u32>()
    };
    assert!(sum(&red, 0) > 2 * sum(&red, 2), "red palette, red sky");
    assert!(sum(&blue, 2) > 2 * sum(&blue, 0), "blue palette, blue sky");
}

#[test]
fn the_world_lights_the_objects() {
    let Some((device, queue)) = setup() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let cube = [cube_at(1.0, false, None)];
    let centre = |renderer: &mut ViewportRenderer, world: &WorldParams| {
        renderer.set_world(world);
        renderer.render(&Camera::default(), &cube);
        let img = read_rgba(&device, &queue, renderer.color_texture().expect("target"));
        pixel(&img, W / 2, H / 2)
    };
    let classic = centre(&mut renderer, &empty_world());
    let red = WorldParams {
        palette: [[1.0, 0.05, 0.05]; 3],
        nebula_amount: 1.0,
        ..empty_world()
    };
    let in_red = centre(&mut renderer, &red);
    assert!(
        i32::from(in_red[0]) - i32::from(in_red[2]) > i32::from(classic[0]) - i32::from(classic[2]),
        "a red sky reddens the cube: {classic:?} -> {in_red:?}"
    );
    let dark = centre(
        &mut renderer,
        &WorldParams {
            light_intensity: 0.0,
            ..empty_world()
        },
    );
    assert!(
        luma(dark) < luma(classic) / 4,
        "no light, no shading: {dark:?}"
    );
}

#[test]
fn an_invalid_world_keeps_the_previous_one() {
    let Some((device, queue)) = setup() else {
        return;
    };
    let mut renderer = plain_renderer(&device, &queue);
    let good = WorldParams::default();
    let before = sky_shot(&device, &queue, &mut renderer, &good);
    let bad = WorldParams {
        nebula_amount: f32::NAN,
        seed: 99,
        ..good
    };
    let after = sky_shot(&device, &queue, &mut renderer, &bad);
    assert_eq!(changed_pixels(&before, &after), 0);
}
