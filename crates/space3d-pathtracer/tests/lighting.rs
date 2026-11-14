//! Light that is not a lamp: glowing meshes and the world's nebula, against closed forms.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_pathtracer::{PtCamera, PtMaterial, PtObject, PtScene};
use space3d_spacekit::{WorldParams, nebula_color};

const W: u32 = 48;
const H: u32 = 36;

/// Black surface that only emits `strength` (radiance, both sides).
fn glow(strength: f32) -> PtMaterial {
    PtMaterial {
        base_color: [0.0; 3],
        metallic: 0.0,
        roughness: 1.0,
        specular: 0.0,
        emission: [strength; 3],
        ..PtMaterial::DEFAULT
    }
}

fn near(value: f32, expected: f32, tolerance: f32) -> bool {
    (value - expected).abs() <= tolerance * expected
}

#[test]
fn a_glowing_ball_lights_the_floor_like_its_solid_angle() {
    let Some(gpu) = device() else { return };
    // Radiance 10 ball of radius 0.5 centred 3 above the floor: the irradiance below it is
    // pi * L * (r / d)^2, so a matte floor of albedo 0.5 shows albedo * L * (r / d)^2.
    let scene = PtScene {
        objects: vec![
            PtObject::new(plane(60.0), DMat4::IDENTITY, 1),
            PtObject::new(
                sphere(0.5),
                DMat4::from_translation(DVec3::new(0.0, 3.0, 0.0)),
                2,
            ),
        ],
        materials: vec![matte([0.5; 3]), glow(10.0)],
        ..PtScene::default()
    };
    let camera = PtCamera::look_at(
        DVec3::new(4.0, 1.5, 0.0),
        DVec3::ZERO,
        DVec3::Y,
        30f64.to_radians(),
    );
    let image = render(&gpu, &scene, &camera, &options(W, H, 512));
    let m = mean(&image, W, 22, 16, 26, 20);
    let expected = 0.5 * 10.0 * (0.5f32 / 3.0).powi(2);
    // The ball is a 48 x 24 polyhedron: a little smaller than the sphere.
    for c in m {
        assert!(near(c, expected, 0.06), "{m:?} vs {expected}");
    }
}

#[test]
fn a_glowing_enclosure_is_a_white_furnace() {
    let Some(gpu) = device() else { return };
    // A white ball inside a shell that glows with radiance 1 shows 1 (same bounds as the sky
    // furnace): every glowing triangle is sampled, and rays that find one are weighed against it.
    for (metallic, roughness, low, high) in [
        (0.0, 1.0, 0.96, 1.03),
        (0.0, 0.3, 0.96, 1.03),
        (1.0, 0.2, 0.96, 1.03),
        // Rough metals: the multiple-scattering lobe is evaluated by the shadow rays (`brdf`)
        // and by the bounces (`bounce`); both must agree for the sum to stay 1.
        (1.0, 0.6, 0.96, 1.03),
        (1.0, 1.0, 0.94, 1.03),
    ] {
        let scene = PtScene {
            objects: vec![
                PtObject::new(sphere(1.0), DMat4::IDENTITY, 1),
                PtObject::new(sphere(20.0), DMat4::IDENTITY, 2),
            ],
            materials: vec![
                PtMaterial {
                    base_color: [1.0; 3],
                    metallic,
                    roughness,
                    specular: 0.5,
                    emission: [0.0; 3],
                    ..PtMaterial::DEFAULT
                },
                glow(1.0),
            ],
            ..PtScene::default()
        };
        let image = render(&gpu, &scene, &top_camera(4.0, 30.0), &options(W, H, 256));
        let m = mean(&image, W, 20, 14, 28, 22);
        for c in m {
            assert!(
                (low..=high).contains(&c),
                "enclosure metallic {metallic} roughness {roughness}: {m:?}"
            );
        }
    }
}

/// A nebula-rich world (every part of the sky glows a little).
fn bright_world(light_intensity: f32) -> WorldParams {
    WorldParams {
        nebula_amount: 1.0,
        nebula_glow: 2.0,
        light_intensity,
        ..WorldParams::default()
    }
}

/// Radiance of a matte floor of albedo `albedo` under the world: `albedo / pi` times the
/// irradiance, integrated on a fine grid of the upper hemisphere with the reference nebula.
fn floor_reference(world: &WorldParams, sky: [f32; 3], albedo: f32) -> [f32; 3] {
    let (nphi, ny) = (360, 180);
    let mut e = [0.0f64; 3];
    for j in 0..ny {
        let y = (j as f32 + 0.5) / ny as f32;
        let s = (1.0 - y * y).sqrt();
        for i in 0..nphi {
            let phi = std::f32::consts::TAU * (i as f32 + 0.5) / nphi as f32;
            let n = nebula_color(world, [s * phi.cos(), y, s * phi.sin()]);
            for k in 0..3 {
                let l = sky[k] + world.light_intensity * n[k];
                e[k] += f64::from(l * y);
            }
        }
    }
    let cell = std::f64::consts::TAU / f64::from(nphi) / f64::from(ny);
    e.map(|v| (f64::from(albedo) * v * cell / std::f64::consts::PI) as f32)
}

fn floor_scene(world: Option<WorldParams>, sky: [f32; 3]) -> PtScene {
    PtScene {
        objects: vec![PtObject::new(plane(60.0), DMat4::IDENTITY, 1)],
        materials: vec![matte([0.8; 3])],
        sky,
        world,
        ..PtScene::default()
    }
}

#[test]
fn the_nebula_lights_a_floor_like_its_integrated_irradiance() {
    let Some(gpu) = device() else { return };
    let sky = [0.02, 0.02, 0.02];
    for gain in [1.0, 2.0] {
        let world = bright_world(gain);
        let scene = floor_scene(Some(world), sky);
        let image = render(&gpu, &scene, &top_camera(4.0, 30.0), &options(W, H, 256));
        let m = mean(&image, W, 12, 9, 36, 27);
        let expected = floor_reference(&world, sky, 0.8);
        for k in 0..3 {
            assert!(
                near(m[k], expected[k], 0.05),
                "gain {gain}: {m:?} vs {expected:?}"
            );
        }
    }
}

#[test]
fn the_nebula_gives_the_scene_its_own_colours_and_a_dark_world_does_not() {
    let Some(gpu) = device() else { return };
    // Blue-only nebula: the floor turns blue; with `light_intensity` 0 it is lit by nothing.
    let mut blue = bright_world(1.0);
    blue.palette = [[0.0, 0.1, 1.0]; 3];
    let lit = render(
        &gpu,
        &floor_scene(Some(blue), [0.0; 3]),
        &top_camera(4.0, 30.0),
        &options(W, H, 128),
    );
    let m = mean(&lit, W, 12, 9, 36, 27);
    assert!(
        m[2] > 0.05 && m[2] > 5.0 * m[0] && m[2] > 2.0 * m[1],
        "{m:?}"
    );
    let dark = WorldParams {
        light_intensity: 0.0,
        ..blue
    };
    let unlit = render(
        &gpu,
        &floor_scene(Some(dark), [0.0; 3]),
        &top_camera(4.0, 30.0),
        &options(W, H, 16),
    );
    assert_eq!(mean(&unlit, W, 12, 9, 36, 27), [0.0; 3]);
}

#[test]
fn the_camera_sees_the_nebula_as_the_viewport_paints_it() {
    let Some(gpu) = device() else { return };
    // Stars are checked in `stars.rs`: here the sky is the nebula alone.
    let world = WorldParams {
        star_density: 0.0,
        ..bright_world(0.5)
    };
    let scene = PtScene {
        world: Some(world),
        ..PtScene::default()
    };
    let camera = PtCamera::look_at(
        DVec3::ZERO,
        DVec3::new(0.3, 1.0, 0.2),
        DVec3::Z,
        30f64.to_radians(),
    );
    let image = render(&gpu, &scene, &camera, &options(W, H, 8));
    // Reference at the pixel centres, then compare in aggregate (the samples are jittered).
    let tan = (camera.fov_y * 0.5).tan();
    let aspect = f64::from(W) / f64::from(H);
    let (mut diff, mut total) = (0.0f64, 0.0f64);
    for y in 0..H {
        for x in 0..W {
            let nx = (f64::from(x) + 0.5) / f64::from(W) * 2.0 - 1.0;
            let ny = 1.0 - (f64::from(y) + 0.5) / f64::from(H) * 2.0;
            let d = (camera.forward + camera.right * (nx * tan * aspect) + camera.up * (ny * tan))
                .normalize();
            // The camera sees the nebula at full strength whatever `light_intensity` says.
            let expect = nebula_color(&world, [d.x as f32, d.y as f32, d.z as f32]);
            let got = image[(y * W + x) as usize];
            for k in 0..3 {
                diff += f64::from((got[k] - expect[k]).abs());
                total += f64::from(expect[k]);
            }
        }
    }
    assert!(total > 10.0, "the test sky should not be dark ({total})");
    assert!(diff / total < 0.06, "mean relative error {}", diff / total);
}

#[test]
#[ignore = "writes a picture; run by hand with SPACE3D_PT_DUMP=dir"]
fn demo_nebula_and_glow() {
    let Some(gpu) = device() else { return };
    let scene = PtScene {
        objects: vec![
            PtObject::new(plane(40.0), DMat4::IDENTITY, 1),
            PtObject::new(
                sphere(1.0),
                DMat4::from_translation(DVec3::new(0.0, 1.0, 0.0)),
                2,
            ),
            PtObject::new(
                sphere(0.25),
                DMat4::from_translation(DVec3::new(1.8, 0.5, 1.2)),
                3,
            ),
        ],
        materials: vec![
            matte([0.6; 3]),
            PtMaterial {
                base_color: [0.9, 0.5, 0.2],
                metallic: 1.0,
                roughness: 0.35,
                specular: 0.5,
                emission: [0.0; 3],
                ..PtMaterial::DEFAULT
            },
            glow(12.0),
        ],
        world: Some(WorldParams {
            nebula_amount: 1.0,
            nebula_glow: 1.5,
            ..WorldParams::default()
        }),
        ..PtScene::default()
    };
    let camera = PtCamera::look_at(
        DVec3::new(3.5, 1.6, 4.0),
        DVec3::new(0.0, 0.9, 0.0),
        DVec3::Y,
        50f64.to_radians(),
    );
    let image = render(&gpu, &scene, &camera, &options(640, 400, 256));
    dump("nebula_and_glow", &image, 640);
}
