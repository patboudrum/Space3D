//! The path tracer against closed-form images (white furnace, lit plane, shadows, point and
//! area lights) and against itself (tiling, seed, convergence).

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_pathtracer::{PtCamera, PtMaterial, PtObject, PtScene};
use space3d_spacekit::LightKind;

const W: u32 = 48;
const H: u32 = 36;

fn plane_scene(albedo: f32) -> PtScene {
    PtScene {
        objects: vec![PtObject::new(plane(20.0), DMat4::IDENTITY, 1)],
        materials: vec![matte([albedo; 3])],
        ..PtScene::default()
    }
}

#[test]
fn white_furnace_keeps_the_sky_radiance() {
    let Some(gpu) = device() else { return };
    // A white ball in a sky of radiance 1 stays 1 whatever its roughness: the lobe's multiple
    // scattering (Kulla-Conty) returns what a single-scattering GGX lobe loses (0.92 at
    // roughness 0.5 and 0.31 at 1 for a white metal before the compensation). It must never gain
    // energy either. (metallic, roughness, lowest, highest accepted radiance.)
    let cases = [
        (0.0, 1.0, 0.97, 1.02),
        (0.0, 0.3, 0.97, 1.02),
        (1.0, 0.05, 0.98, 1.02),
        (1.0, 0.2, 0.97, 1.02),
        (1.0, 0.5, 0.97, 1.02),
        (1.0, 0.8, 0.96, 1.02),
        (1.0, 1.0, 0.95, 1.02),
    ];
    for (metallic, roughness, low, high) in cases {
        let scene = PtScene {
            objects: vec![PtObject::new(sphere(1.0), DMat4::IDENTITY, 1)],
            materials: vec![PtMaterial {
                base_color: [1.0; 3],
                metallic,
                roughness,
                specular: 0.5,
                emission: [0.0; 3],
                ..PtMaterial::DEFAULT
            }],
            sky: [1.0; 3],
            ..PtScene::default()
        };
        let image = render(&gpu, &scene, &top_camera(4.0, 30.0), &options(W, H, 256));
        let m = mean(&image, W, 20, 14, 28, 22);
        for c in m {
            assert!(
                (low..=high).contains(&c),
                "furnace metallic {metallic} roughness {roughness}: {m:?}"
            );
        }
    }
}

#[test]
fn sun_on_a_matte_plane_follows_lambert() {
    let Some(gpu) = device() else { return };
    // Sun 60 degrees from the vertical, radiance 2: out = albedo * radiance * cos(theta).
    let mut scene = plane_scene(0.5);
    let dir = DVec3::new(0.866, -0.5, 0.0);
    scene.lights = vec![light(LightKind::Sun, DVec3::ZERO, dir, |l| {
        l.intensity = 2.0;
        l.size = 0.5;
    })];
    let image = render(&gpu, &scene, &top_camera(6.0, 40.0), &options(W, H, 64));
    let m = mean(&image, W, 16, 12, 32, 24);
    let expected = 0.5 * 2.0 * 0.5;
    for c in m {
        assert!(
            (c - expected).abs() < 0.05 * expected + 0.01,
            "{m:?} vs {expected}"
        );
    }
}

#[test]
fn an_occluder_casts_a_shadow_and_the_rest_stays_lit() {
    let Some(gpu) = device() else { return };
    let mut scene = plane_scene(0.5);
    // A slab hovering over x in -2..0 (z in -3..3); the sun is straight overhead.
    scene.objects.push(PtObject::new(
        flat(space3d_mesh::primitives::cuboid(DVec3::new(2.0, 0.2, 6.0))),
        DMat4::from_translation(DVec3::new(-1.0, 1.0, 0.0)),
        1,
    ));
    scene.lights = vec![light(LightKind::Sun, DVec3::ZERO, DVec3::NEG_Y, |l| {
        l.intensity = 2.0;
        l.size = 0.0;
    })];
    // From the front and above, the floor behind the slab shows through to the sides of it.
    let camera = PtCamera::look_at(
        DVec3::new(0.0, 4.0, 8.0),
        DVec3::new(0.0, 0.0, 0.0),
        DVec3::Y,
        45f64.to_radians(),
    );
    let image = render(&gpu, &scene, &camera, &options(W, H, 32));
    dump("shadow", &image, W);
    // The floor in front of the slab's shadow (z > 3) is lit: albedo * radiance = 1.
    let sunny = mean(&image, W, 4, 33, 44, 36);
    assert!((sunny[0] - 1.0).abs() < 0.03, "sunlit floor {sunny:?}");
    // Shadow: pixels of the floor beyond the slab, at x < 0 and z between -3 and 3, are dark
    // where the slab does not hide them: found by the darkest region of the picture.
    let darkest = image.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min);
    assert!(darkest < 0.02, "a shadow must be black (sky 0): {darkest}");
    let lit = image.iter().filter(|p| (p[0] - 1.0).abs() < 0.03).count();
    let dark = image.iter().filter(|p| p[0] < 0.02).count();
    assert!(lit > 200 && dark > 60, "lit {lit}, dark {dark}");
}

#[test]
fn a_point_light_follows_the_inverse_square_law() {
    let Some(gpu) = device() else { return };
    let mut scene = plane_scene(0.5);
    scene.lights = vec![light(
        LightKind::Point,
        DVec3::new(0.0, 2.0, 0.0),
        DVec3::NEG_Y,
        |l| {
            l.intensity = 8.0;
            l.size = 0.1;
        },
    )];
    let image = render(&gpu, &scene, &top_camera(6.0, 40.0), &options(W, H, 64));
    // Straight under the light: albedo * radiance / h^2 (the camera is above the light and
    // sees the plane past the tiny ball).
    let m = mean(&image, W, 22, 16, 26, 20);
    let expected = 0.5 * 8.0 / 4.0;
    assert!(
        (m[0] - expected).abs() < 0.06 * expected,
        "{m:?} vs {expected}"
    );
}

#[test]
fn an_area_light_lights_only_the_side_it_shines_on() {
    let Some(gpu) = device() else { return };
    let mut scene = plane_scene(0.5);
    scene.lights = vec![light(
        LightKind::Area,
        DVec3::new(0.0, 2.0, 0.0),
        DVec3::NEG_Y,
        |l| {
            l.intensity = 8.0;
            l.size = 0.3;
            l.height = 0.3;
        },
    )];
    let image = render(&gpu, &scene, &top_camera(6.0, 40.0), &options(W, H, 64));
    let m = mean(&image, W, 22, 16, 26, 20);
    let expected = 0.5 * 8.0 / 4.0;
    assert!(
        (m[0] - expected).abs() < 0.06 * expected,
        "below {m:?} vs {expected}"
    );
    // The same light turned upwards leaves the floor dark.
    scene.lights = vec![light(
        LightKind::Area,
        DVec3::new(0.0, 2.0, 0.0),
        DVec3::Y,
        |l| {
            l.intensity = 8.0;
            l.size = 0.3;
            l.height = 0.3;
        },
    )];
    let image = render(&gpu, &scene, &top_camera(6.0, 40.0), &options(W, H, 16));
    let m = mean(&image, W, 22, 16, 26, 20);
    assert!(m[0] < 0.01, "back of the light {m:?}");
}

#[test]
fn emission_shows_directly() {
    let Some(gpu) = device() else { return };
    let mut scene = plane_scene(0.5);
    scene.materials[0].emission = [0.2, 0.4, 0.8];
    let image = render(&gpu, &scene, &top_camera(6.0, 40.0), &options(W, H, 4));
    let m = mean(&image, W, 16, 12, 32, 24);
    for (c, e) in m.iter().zip([0.2, 0.4, 0.8]) {
        assert!((c - e).abs() < 1e-3, "{m:?}");
    }
}

fn busy_scene() -> PtScene {
    PtScene {
        objects: vec![
            PtObject::new(plane(20.0), DMat4::IDENTITY, 1),
            PtObject::new(
                sphere(1.0),
                DMat4::from_translation(DVec3::new(0.0, 1.0, 0.0)),
                2,
            ),
        ],
        materials: vec![
            matte([0.6; 3]),
            PtMaterial {
                base_color: [0.9, 0.5, 0.2],
                metallic: 1.0,
                roughness: 0.5,
                specular: 0.5,
                emission: [0.0; 3],
                ..PtMaterial::DEFAULT
            },
        ],
        lights: vec![
            light(
                LightKind::Area,
                DVec3::new(2.0, 4.0, 1.0),
                DVec3::new(-2.0, -4.0, -1.0),
                |l| {
                    l.intensity = 60.0;
                    l.size = 1.5;
                    l.height = 1.5;
                },
            ),
            light(
                LightKind::Sun,
                DVec3::ZERO,
                DVec3::new(-0.3, -1.0, -0.2),
                |l| {
                    l.intensity = 0.6;
                    l.size = 4.0;
                },
            ),
        ],
        sky: [0.15, 0.2, 0.3],
        ..PtScene::default()
    }
}

fn busy_camera() -> PtCamera {
    PtCamera::look_at(
        DVec3::new(3.5, 2.5, 4.0),
        DVec3::new(0.0, 0.8, 0.0),
        DVec3::Y,
        40f64.to_radians(),
    )
}

#[test]
fn tiles_do_not_change_the_picture() {
    let Some(gpu) = device() else { return };
    let scene = busy_scene();
    let mut whole = options(W, H, 8);
    whole.tile = 4096;
    let mut tiled = whole;
    tiled.tile = 16; // 3 x 3 tiles, the last ones partial
    let a = render(&gpu, &scene, &busy_camera(), &whole);
    let b = render(&gpu, &scene, &busy_camera(), &tiled);
    assert_eq!(a, b, "a tile must not change a pixel");
}

#[test]
fn the_same_seed_gives_the_same_picture_and_another_seed_another_noise() {
    let Some(gpu) = device() else { return };
    let scene = busy_scene();
    let mut o = options(W, H, 4);
    let a = render(&gpu, &scene, &busy_camera(), &o);
    assert_eq!(a, render(&gpu, &scene, &busy_camera(), &o));
    o.seed = 7;
    assert_ne!(a, render(&gpu, &scene, &busy_camera(), &o));
}

fn rmse(a: &[[f32; 4]], b: &[[f32; 4]]) -> f64 {
    let sum: f64 = a
        .iter()
        .zip(b)
        .map(|(p, q)| (0..3).map(|k| f64::from(p[k] - q[k]).powi(2)).sum::<f64>())
        .sum();
    (sum / (a.len() * 3) as f64).sqrt()
}

#[test]
fn the_image_converges_to_a_reference() {
    let Some(gpu) = device() else { return };
    let scene = busy_scene();
    let mut reference_options = options(W, H, 2048);
    reference_options.seed = 99;
    let reference = render(&gpu, &scene, &busy_camera(), &reference_options);
    let mean_value = mean(&reference, W, 0, 0, W, H);
    assert!(
        mean_value[0] > 0.05,
        "the reference is not black: {mean_value:?}"
    );
    let errors: Vec<f64> = [2u32, 16, 128]
        .iter()
        .map(|&spp| {
            rmse(
                &render(&gpu, &scene, &busy_camera(), &options(W, H, spp)),
                &reference,
            )
        })
        .collect();
    eprintln!("rmse at 2 / 16 / 128 spp: {errors:?}");
    // Monte Carlo error falls like 1 / sqrt(samples): each x8 of samples must at least halve it.
    assert!(errors[1] < 0.55 * errors[0], "{errors:?}");
    assert!(errors[2] < 0.55 * errors[1], "{errors:?}");
}

#[test]
fn a_tiny_gpu_job_per_step() {
    let Some(gpu) = device() else { return };
    use space3d_pathtracer::{PathTracer, Progress};
    let tracer = PathTracer::new(&gpu.0, &gpu.1);
    let mut o = options(W, H, 3);
    o.tile = 16;
    let mut job = tracer
        .begin(&busy_scene(), &busy_camera(), &o)
        .expect("begin");
    assert_eq!(job.total_steps(), 3 * 3 * 3);
    let mut steps = 0;
    while let Progress::Running(share) = job.step() {
        steps += 1;
        assert!((0.0..1.0).contains(&share));
    }
    assert_eq!(steps + 1, job.total_steps());
    assert_eq!(job.samples_done(), 3);
    assert!(job.triangle_count() > 1000);
}

/// `SPACE3D_PT_DUMP=dir cargo test -p space3d-pathtracer --test convergence -- --ignored`
/// writes a 640 x 400, 256-sample picture of the busy scene for a look with the eyes.
#[test]
#[ignore = "writes a picture; run by hand"]
fn demo_busy_scene() {
    let Some(gpu) = device() else { return };
    let image = render(&gpu, &busy_scene(), &busy_camera(), &options(640, 400, 256));
    dump("busy", &image, 640);
}
