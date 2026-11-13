//! Headless GPU tests of atmospheres, clouds and city lights: the halo shows outside the planet,
//! follows the light, and the night side glows only where there are cities.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_render::{Camera, DrawObject, ViewportRenderer};
use space3d_spacekit::{PlanetKind, PlanetParams, lighting};

const RADIUS: f64 = 1.5;

fn setup() -> Option<(wgpu::Device, wgpu::Queue)> {
    let found = device();
    if found.is_none() {
        eprintln!("no GPU adapter available; skipping");
    }
    found
}

/// A terrestrial planet with only the features under test switched on.
fn planet(atmosphere: f32, clouds: f32, city_lights: f32) -> PlanetParams {
    PlanetParams {
        atmosphere,
        clouds,
        city_lights,
        ..PlanetParams::new(PlanetKind::Terrestrial, 5)
    }
}

fn object(planet: PlanetParams) -> DrawObject {
    DrawObject {
        planet: Some(planet),
        ..DrawObject::new(
            CUBE,
            DMat4::from_translation(DVec3::new(0.0, RADIUS, 0.0))
                * DMat4::from_scale(DVec3::splat(RADIUS)),
        )
    }
}

/// A camera looking at the planet from a low elevation, `sun_side` degrees (around the vertical)
/// away from the light: 0 sees the lit side, 180 the night side.
fn camera(sun_side: f64) -> Camera {
    let l = lighting(&empty_world()).key_dir.map(f64::from);
    Camera {
        target: DVec3::new(0.0, RADIUS, 0.0),
        distance: 7.0,
        yaw: l[0].atan2(l[2]) + sun_side.to_radians(),
        pitch: 0.15,
        ..Camera::default()
    }
}

fn render(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    renderer: &mut ViewportRenderer,
    camera: &Camera,
    planets: &[PlanetParams],
) -> Vec<u8> {
    let objects: Vec<_> = planets.iter().copied().map(object).collect();
    renderer.render(camera, &objects);
    let image = read_rgba(device, queue, renderer.color_texture().expect("target"));
    if let Some(dir) = std::env::var_os("SPACE3D_PLANET_OUT") {
        let key: Vec<String> = planets
            .iter()
            .map(|p| format!("{}-{}-{}", p.atmosphere, p.clouds, p.city_lights))
            .collect();
        let name = format!("atmo-{:.0}-{}.ppm", camera.yaw.to_degrees(), key.join("_"));
        let mut ppm = format!("P6\n{W} {H}\n255\n").into_bytes();
        ppm.extend(image.chunks(4).flat_map(|p| p[..3].to_vec()));
        std::fs::write(std::path::Path::new(&dir).join(name), ppm).unwrap();
    }
    image
}

/// Sum over the image of how far each pixel is from `reference`.
fn light_added(img: &[u8], reference: &[u8]) -> u64 {
    img.chunks(4)
        .zip(reference.chunks(4))
        .map(|(p, q)| (0..3).map(|k| u64::from(p[k].abs_diff(q[k]))).sum::<u64>())
        .sum()
}

#[test]
fn an_atmosphere_is_a_blue_halo_around_the_planet() {
    let Some(gpu) = setup() else {
        return;
    };
    let (device, queue) = &gpu;
    let mut renderer = renderer_with_cube(device, queue);
    let cam = camera(70.0);
    let empty = {
        renderer.render(&cam, &[]);
        read_rgba(device, queue, renderer.color_texture().unwrap())
    };
    let bare = render(
        (device, queue),
        &mut renderer,
        &cam,
        &[planet(0.0, 0.0, 0.0)],
    );
    let halo = render(
        (device, queue),
        &mut renderer,
        &cam,
        &[planet(1.0, 0.0, 0.0)],
    );
    // Pixels the bare planet does not cover but the atmosphere does.
    let (mut outside, mut red, mut blue) = (0u32, 0u32, 0u32);
    for i in 0..W * H {
        let (x, y) = (i % W, i / W);
        if pixel(&bare, x, y) == pixel(&empty, x, y) && pixel(&halo, x, y) != pixel(&empty, x, y) {
            outside += 1;
            red += u32::from(pixel(&halo, x, y)[0]);
            blue += u32::from(pixel(&halo, x, y)[2]);
        }
    }
    assert!(
        outside > 150,
        "only {outside} halo pixels outside the planet"
    );
    assert!(blue * 4 > red * 5, "the halo is blue: r {red}, b {blue}");
    // No atmosphere, no halo; and it is deterministic.
    let again = render(
        (device, queue),
        &mut renderer,
        &cam,
        &[planet(0.0, 0.0, 0.0)],
    );
    assert_eq!(changed_pixels(&bare, &again), 0);
    let more = render(
        (device, queue),
        &mut renderer,
        &cam,
        &[planet(0.3, 0.0, 0.0)],
    );
    assert!(
        light_added(&halo, &empty) > light_added(&more, &empty),
        "a thicker atmosphere shows more"
    );
}

#[test]
fn the_halo_follows_the_light() {
    let Some(gpu) = setup() else {
        return;
    };
    let (device, queue) = &gpu;
    let mut renderer = renderer_with_cube(device, queue);
    let mut added = |sun_side: f64| {
        let cam = camera(sun_side);
        let bare = render(
            (device, queue),
            &mut renderer,
            &cam,
            &[planet(0.0, 0.0, 0.0)],
        );
        let halo = render(
            (device, queue),
            &mut renderer,
            &cam,
            &[planet(1.0, 0.0, 0.0)],
        );
        light_added(&halo, &bare)
    };
    let day = added(30.0);
    let dusk = added(100.0);
    let night = added(180.0);
    assert!(
        day > dusk && dusk > night,
        "day {day}, dusk {dusk}, night {night}"
    );
    assert!(
        day * 2 > night * 3,
        "the night side is darker: {day} vs {night}"
    );
}

#[test]
fn clouds_cover_the_planet_and_gas_giants_have_none() {
    let Some(gpu) = setup() else {
        return;
    };
    let (device, queue) = &gpu;
    let mut renderer = renderer_with_cube(device, queue);
    let cam = camera(20.0);
    let mut look = |p: PlanetParams| render((device, queue), &mut renderer, &cam, &[p]);
    let clear = look(planet(0.0, 0.0, 0.0));
    let some = look(planet(0.0, 0.5, 0.0));
    let heavy = look(planet(0.0, 1.0, 0.0));
    assert!(
        changed_pixels(&clear, &some) > 500,
        "clouds change the planet"
    );
    assert!(
        changed_pixels(&some, &heavy) > 500,
        "more clouds, another picture"
    );
    assert_eq!(changed_pixels(&heavy, &look(planet(0.0, 1.0, 0.0))), 0);
    // White clouds over a dark blue sea lift the mean brightness.
    let mean = |img: &[u8]| light_added(img, &clear);
    assert!(mean(&heavy) > mean(&some));
    let gas = |clouds| PlanetParams {
        atmosphere: 0.0,
        clouds,
        ..PlanetParams::new(PlanetKind::Gas, 5)
    };
    assert_eq!(changed_pixels(&look(gas(0.0)), &look(gas(1.0))), 0);
}

#[test]
fn cities_glow_on_the_night_side_only() {
    let Some(gpu) = setup() else {
        return;
    };
    let (device, queue) = &gpu;
    let mut renderer = renderer_with_cube(device, queue);
    let mut extra = |sun_side: f64, lights: f32| {
        let cam = camera(sun_side);
        let off = render(
            (device, queue),
            &mut renderer,
            &cam,
            &[planet(0.0, 0.0, 0.0)],
        );
        let on = render(
            (device, queue),
            &mut renderer,
            &cam,
            &[planet(0.0, 0.0, lights)],
        );
        (light_added(&on, &off), on, off)
    };
    let (night, on, off) = extra(180.0, 1.0);
    let (day, ..) = extra(0.0, 1.0);
    assert!(night > 400, "the night side shows cities: {night}");
    assert!(
        night > day * 5,
        "lit land hides them: night {night}, day {day}"
    );
    // Warm light: more red than blue where the lights were added.
    let (mut r, mut b) = (0u64, 0u64);
    for (p, q) in on.chunks(4).zip(off.chunks(4)) {
        r += u64::from(p[0].saturating_sub(q[0]));
        b += u64::from(p[2].saturating_sub(q[2]));
    }
    assert!(r > b * 3 / 2, "warm lights: r {r}, b {b}");
    let (dim, ..) = extra(180.0, 0.3);
    assert!(night > dim, "brighter lights show more");
}

#[test]
fn clouds_on_screen_are_where_the_cpu_reference_puts_them() {
    let Some(gpu) = setup() else {
        return;
    };
    let (device, queue) = &gpu;
    let mut renderer = renderer_with_cube(device, queue);
    let cam = camera(20.0);
    let clear = planet(0.0, 0.0, 0.0);
    let cloudy = planet(0.0, 0.8, 0.0);
    let (without, with) = (
        render((device, queue), &mut renderer, &cam, &[clear]),
        render((device, queue), &mut renderer, &cam, &[cloudy]),
    );
    let (right, up, forward) = cam.basis();
    let eye = (cam.eye() - DVec3::new(0.0, RADIUS, 0.0)).as_vec3();
    let tan = (cam.fov_y * 0.5).tan() as f32;
    let aspect = W as f32 / H as f32;
    let (mut dense, mut changed, mut thin, mut same) = (0, 0, 0, 0);
    for y in (3..H).step_by(3) {
        for x in (3..W).step_by(3) {
            let nx = (x as f32 + 0.5) / W as f32 * 2.0 - 1.0;
            let ny = 1.0 - (y as f32 + 0.5) / H as f32 * 2.0;
            let ray = (forward + right * (nx * tan * aspect) + up * (ny * tan)).normalize();
            let b = eye.dot(ray);
            let disc = b * b - (eye.length_squared() - (RADIUS * RADIUS) as f32);
            if disc < 0.1 {
                continue;
            }
            let n = (eye + ray * (-b - disc.sqrt())).normalize();
            let density = space3d_spacekit::cloud_density(&cloudy, n.to_array());
            let (a, c) = (pixel(&without, x, y), pixel(&with, x, y));
            let delta = (0..3).map(|k| u32::from(a[k].abs_diff(c[k]))).sum::<u32>();
            if density > 0.95 {
                dense += 1;
                changed += u32::from(delta > 30);
            } else if density < 0.001 {
                thin += 1;
                // Clear sky: only a shadow of a nearby cloud can change the pixel.
                same += u32::from(delta < 8 || c[0] <= a[0]);
            }
        }
    }
    assert!(
        dense > 30 && thin > 30,
        "samples: {dense} dense, {thin} clear"
    );
    assert!(
        changed * 10 > dense * 8,
        "{changed} of {dense} dense pixels show a cloud"
    );
    assert!(
        same * 10 > thin * 9,
        "{same} of {thin} clear pixels are untouched"
    );
}
