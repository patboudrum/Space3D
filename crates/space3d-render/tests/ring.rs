//! Headless GPU tests of rings and moons: the ring on screen follows the CPU density, the planet
//! and the ring shade each other in both directions, and a moon's craters match the CPU surface.

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3, Vec3Swizzles};
use space3d_render::{Camera, DrawObject, ViewportRenderer};
use space3d_spacekit::{
    PlanetKind, PlanetParams, lighting, planet_shadow_on_ring, planet_surface, ring_density,
    ring_shadow_on_planet,
};

const RADIUS: f64 = 1.5;

fn setup() -> Option<(wgpu::Device, wgpu::Queue)> {
    let found = device();
    if found.is_none() {
        eprintln!("no GPU adapter available; skipping");
    }
    found
}

/// A gas giant (no atmosphere) with a ring of the given opacity.
fn ringed(ring: f32) -> PlanetParams {
    PlanetParams {
        atmosphere: 0.0,
        ring,
        ring_inner: 1.3,
        ring_outer: 2.6,
        ..PlanetParams::new(PlanetKind::Gas, 3)
    }
}

/// Planet at height `RADIUS`, its equator tilted by `tilt` radians about the z axis.
fn world(tilt: f64) -> DMat4 {
    DMat4::from_translation(DVec3::new(0.0, RADIUS, 0.0))
        * DMat4::from_quat(DQuat::from_rotation_z(tilt))
        * DMat4::from_scale(DVec3::splat(RADIUS))
}

fn shot_of(
    gpu: (&wgpu::Device, &wgpu::Queue),
    renderer: &mut ViewportRenderer,
    camera: &Camera,
    planet: PlanetParams,
    tilt: f64,
) -> Vec<u8> {
    let object = DrawObject {
        planet: Some(planet),
        ..DrawObject::new(CUBE, world(tilt))
    };
    renderer.render(camera, &[object]);
    read_rgba(gpu.0, gpu.1, renderer.color_texture().expect("target"))
}

fn camera(pitch: f64) -> Camera {
    Camera {
        target: DVec3::new(0.0, RADIUS, 0.0),
        distance: 9.0,
        yaw: 0.4,
        pitch,
        ..Camera::default()
    }
}

/// What the ray through pixel `(x, y)` meets, in planet space (radii).
struct Ray {
    /// Where the ray crosses the ring plane, if in front of the eye.
    plane: Option<DVec3>,
    /// Surface point and direction if the ray hits the planet.
    hit: Option<DVec3>,
}

fn ray_at(camera: &Camera, tilt: f64, x: u32, y: u32) -> Ray {
    let (right, up, forward) = camera.basis_f64();
    let tan = (camera.fov_y * 0.5).tan();
    let aspect = f64::from(W) / f64::from(H);
    let nx = (f64::from(x) + 0.5) / f64::from(W) * 2.0 - 1.0;
    let ny = 1.0 - (f64::from(y) + 0.5) / f64::from(H) * 2.0;
    let dir_world = forward + right * (nx * tan * aspect) + up * (ny * tan);
    let inverse = world(tilt).inverse();
    let origin = inverse.transform_point3(camera.eye());
    let dir = inverse.transform_vector3(dir_world).normalize();
    let plane = (dir.y.abs() > 1e-9)
        .then(|| -origin.y / dir.y)
        .filter(|&t| t > 0.0)
        .map(|t| origin + dir * t);
    let b = origin.dot(dir);
    let disc = b * b - (origin.length_squared() - 1.0);
    let hit = (disc > 0.02).then(|| (origin + dir * (-b - disc.sqrt())).normalize());
    Ray { plane, hit }
}

/// The unit vector towards the key light in planet space.
fn to_light(tilt: f64) -> DVec3 {
    let l = DVec3::from(lighting(&empty_world()).key_dir.map(f64::from));
    world(tilt).inverse().transform_vector3(l).normalize()
}

fn f32s(v: DVec3) -> [f32; 3] {
    v.as_vec3().to_array()
}

#[test]
fn a_ring_follows_the_cpu_density_and_is_off_by_default() {
    let Some(gpu) = setup() else {
        return;
    };
    let gpu = (&gpu.0, &gpu.1);
    let mut renderer = renderer_with_cube(gpu.0, gpu.1);
    let (cam, tilt) = (camera(1.2), 0.0);
    let bare = shot_of(gpu, &mut renderer, &cam, ringed(0.0), tilt);
    let with = shot_of(gpu, &mut renderer, &cam, ringed(1.0), tilt);
    assert_eq!(
        changed_pixels(&bare, &shot_of(gpu, &mut renderer, &cam, ringed(0.0), tilt)),
        0
    );
    assert!(changed_pixels(&bare, &with) > 400, "the ring is drawn");
    let planet = ringed(1.0);
    let l = f32s(to_light(tilt));
    let (mut dense, mut visible, mut empty) = (0, 0, 0);
    for y in 0..H {
        for x in 0..W {
            let ray = ray_at(&cam, tilt, x, y);
            let (Some(p), None) = (ray.plane, ray.hit) else {
                continue;
            };
            let density = ring_density(&planet, p.xz().length() as f32);
            let diff = luma(pixel(&with, x, y)).abs_diff(luma(pixel(&bare, x, y)));
            if density == 0.0 {
                assert_eq!(diff, 0, "no ring at {p:?} ({x}, {y})");
                empty += 1;
            } else if density > 0.6 && planet_shadow_on_ring(f32s(p), l) == 1.0 {
                // The grid is drawn over the ring and hides it on its thin lines.
                dense += 1;
                visible += u32::from(diff > 60);
            }
        }
    }
    assert!(empty > 2000 && dense > 150, "{empty} empty, {dense} dense");
    assert!(
        visible * 10 > dense * 8,
        "{visible} of {dense} dense pixels show the ring"
    );
}

#[test]
fn the_planet_and_its_ring_shade_each_other() {
    let Some(gpu) = setup() else {
        return;
    };
    let gpu = (&gpu.0, &gpu.1);
    let mut renderer = renderer_with_cube(gpu.0, gpu.1);
    // Seen from below with the light above the tilted ring: it shadows the southern hemisphere.
    let (cam, tilt) = (camera(-0.8), 0.4);
    let planet = ringed(1.0);
    let bare = shot_of(gpu, &mut renderer, &cam, ringed(0.0), tilt);
    let with = shot_of(gpu, &mut renderer, &cam, planet, tilt);
    let l = to_light(tilt);
    let (mut shadowed, mut sunlit) = (0, 0);
    let (mut before, mut after) = (0u64, 0u64);
    for y in 0..H {
        for x in 0..W {
            let ray = ray_at(&cam, tilt, x, y);
            let Some(hit) = ray.hit else {
                continue;
            };
            // The ring drawn over this pixel would hide the planet's own shading.
            if ray
                .plane
                .is_some_and(|p| ring_density(&planet, p.xz().length() as f32) > 0.0)
            {
                continue;
            }
            let s = ring_shadow_on_planet(&planet, f32s(hit), f32s(l));
            let (a, b) = (luma(pixel(&bare, x, y)), luma(pixel(&with, x, y)));
            if s > 0.8 && a > 60 {
                // The planet is a polygonal mesh: its surface point is a hair off the sphere's,
                // enough to move a shadow edge by a pixel, so count instead of asserting each.
                shadowed += 1;
                (before, after) = (before + u64::from(a), after + u64::from(b));
            } else if s == 0.0 {
                assert_eq!(a, b, "sunlit pixel ({x}, {y})");
                sunlit += 1;
            }
        }
    }
    assert!(
        shadowed > 15 && sunlit > 300,
        "{shadowed} shadowed, {sunlit} sunlit"
    );
    assert!(
        after * 10 < before * 6,
        "the shadowed pixels lose their light: {before} -> {after}"
    );

    // Tilted so the light skims the ring plane: the planet shades the ring behind it.
    let (cam, tilt) = (camera(1.2), 0.8);
    let bare = shot_of(gpu, &mut renderer, &cam, ringed(0.0), tilt);
    let with = shot_of(gpu, &mut renderer, &cam, planet, tilt);
    let l = to_light(tilt);
    let (mut dark, mut lit) = ((0u64, 0u64), (0u64, 0u64));
    for y in 0..H {
        for x in 0..W {
            let ray = ray_at(&cam, tilt, x, y);
            let (Some(p), None) = (ray.plane, ray.hit) else {
                continue;
            };
            if ring_density(&planet, p.xz().length() as f32) < 0.7 {
                continue;
            }
            let diff = u64::from(luma(pixel(&with, x, y)).abs_diff(luma(pixel(&bare, x, y))));
            let sun = planet_shadow_on_ring(f32s(p), f32s(l));
            if sun == 0.0 {
                dark = (dark.0 + diff, dark.1 + 1);
            } else if sun == 1.0 {
                lit = (lit.0 + diff, lit.1 + 1);
            }
        }
    }
    assert!(dark.1 > 8 && lit.1 > 50, "{} dark, {} lit", dark.1, lit.1);
    let (dark_mean, lit_mean) = (dark.0 / dark.1, lit.0 / lit.1);
    assert!(
        dark_mean * 3 < lit_mean,
        "the ring is dark in the planet's shadow: {dark_mean} vs {lit_mean}"
    );
}

#[test]
fn a_moon_on_screen_matches_the_cpu_craters() {
    let Some(gpu) = setup() else {
        return;
    };
    let gpu = (&gpu.0, &gpu.1);
    let mut renderer = renderer_with_cube(gpu.0, gpu.1);
    // No relief: the normal stays smooth, so brightness follows the albedo.
    let moon = PlanetParams {
        relief: 0.0,
        ..PlanetParams::new(PlanetKind::Moon, 8)
    };
    let cam = camera(0.3);
    let img = shot_of(gpu, &mut renderer, &cam, moon, 0.0);
    assert_eq!(
        changed_pixels(&img, &shot_of(gpu, &mut renderer, &cam, moon, 0.0)),
        0,
        "deterministic"
    );
    let other = shot_of(
        gpu,
        &mut renderer,
        &cam,
        PlanetParams { seed: 9, ..moon },
        0.0,
    );
    assert!(changed_pixels(&img, &other) > 500, "another seed");
    // Brightness on screen against the CPU albedo times the diffuse light: the same craters.
    let l = to_light(0.0);
    let (mut gpu_luma, mut cpu_luma) = (Vec::new(), Vec::new());
    for y in 0..H {
        for x in 0..W {
            let Some(n) = ray_at(&cam, 0.0, x, y).hit else {
                continue;
            };
            let ndl = n.dot(l);
            if ndl < 0.3 {
                continue;
            }
            let albedo = planet_surface(&moon, f32s(n)).albedo;
            // Diffuse light of the default sky, against the linear value of the pixel.
            cpu_luma.push(f64::from(albedo.iter().sum::<f32>()) * (0.1 + ndl));
            let px = pixel(&img, x, y);
            gpu_luma.push(px[..3].iter().map(|&v| linear(v)).sum());
        }
    }
    assert!(cpu_luma.len() > 500, "{} lit pixels", cpu_luma.len());
    let spread = {
        let mean = cpu_luma.iter().sum::<f64>() / cpu_luma.len() as f64;
        (cpu_luma.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / cpu_luma.len() as f64).sqrt()
    };
    assert!(spread > 0.1, "the moon has contrast: {spread}");
    let corr = correlation(&gpu_luma, &cpu_luma);
    assert!(
        corr > 0.85,
        "GPU and CPU craters agree: correlation {corr:.3}"
    );
}

fn linear(byte: u8) -> f64 {
    let v = f64::from(byte) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn correlation(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() as f64;
    let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
    let cov: f64 = a.iter().zip(b).map(|(x, y)| (x - ma) * (y - mb)).sum();
    let va: f64 = a.iter().map(|x| (x - ma).powi(2)).sum();
    let vb: f64 = b.iter().map(|y| (y - mb).powi(2)).sum();
    cov / (va * vb).sqrt()
}
