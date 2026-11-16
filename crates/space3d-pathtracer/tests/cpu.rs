//! The CPU fallback against closed forms and against the GPU tracer (P7.6).

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_pathtracer::{
    CpuLimit, CpuRender, PtCamera, PtMaterial, PtObject, PtScene, RenderOptions, cpu_limits,
};
use space3d_spacekit::LightKind;

const W: u32 = 64;
const H: u32 = 48;

fn cpu(scene: &PtScene, camera: &PtCamera, options: &RenderOptions) -> Vec<[f32; 4]> {
    let mut job = CpuRender::begin(scene, camera, options).expect("begin");
    job.finish();
    job.read_linear()
}

fn near(value: f32, expected: f32, tolerance: f32) -> bool {
    (value - expected).abs() <= tolerance * expected
}

/// Rough metal, rough dielectric, glossy dielectric, a glowing ball and three kinds of lamp on
/// a floor under a dim sky: every path the CPU tracer has.
fn scene() -> PtScene {
    let mut rough_metal = matte([0.9, 0.6, 0.3]);
    rough_metal.metallic = 1.0;
    rough_metal.roughness = 0.45;
    let mut glossy = matte([0.2, 0.5, 0.9]);
    glossy.roughness = 0.25;
    glossy.specular = 0.5;
    let mut glow = matte([0.0; 3]);
    glow.emission = [3.0, 2.5, 1.5];
    let place = |x: f64, y: f64| DMat4::from_translation(DVec3::new(x, y, 0.0));
    PtScene {
        objects: vec![
            PtObject::new(plane(30.0), DMat4::IDENTITY, 1),
            PtObject::new(sphere(0.8), place(-1.8, 0.8), 2),
            PtObject::new(sphere(0.8), place(0.0, 0.8), 3),
            PtObject::new(sphere(0.8), place(1.8, 0.8), 1),
            PtObject::new(sphere(0.25), place(0.9, 2.2), 4),
        ],
        materials: vec![matte([0.6, 0.6, 0.55]), rough_metal, glossy, glow],
        lights: vec![
            light(
                LightKind::Sun,
                DVec3::ZERO,
                DVec3::new(-0.5, -1.0, -0.4),
                |l| {
                    l.intensity = 1.2;
                    l.size = 2.0;
                },
            ),
            light(
                LightKind::Point,
                DVec3::new(-2.5, 3.0, 2.0),
                DVec3::NEG_Y,
                |l| {
                    l.intensity = 40.0;
                    l.size = 0.2;
                    l.color = [1.0, 0.8, 0.6];
                },
            ),
            light(
                LightKind::Area,
                DVec3::new(2.5, 3.5, 1.0),
                DVec3::new(-0.3, -1.0, -0.2),
                |l| {
                    l.intensity = 6.0;
                    l.size = 1.5;
                    l.height = 1.0;
                },
            ),
        ],
        sky: [0.15, 0.18, 0.25],
        smooth_angle: 30.0,
        ..PtScene::default()
    }
}

fn camera() -> PtCamera {
    PtCamera::look_at(
        DVec3::new(0.5, 3.0, 7.0),
        DVec3::new(0.0, 0.8, 0.0),
        DVec3::Y,
        40f64.to_radians(),
    )
}

#[test]
fn the_cpu_matches_closed_forms() {
    // A matte floor of albedo 0.5 under a sun of radiance 1 at 60 degrees from the vertical:
    // radiance = albedo * L * cos(angle) (the lamp's colour is a Lambert radiance).
    let mut sun = light(
        LightKind::Sun,
        DVec3::ZERO,
        DVec3::new(0.0, -0.5, -(0.75f64).sqrt()),
        |l| {
            l.size = 0.0;
        },
    );
    sun.light.intensity = 1.0;
    let floor = PtScene {
        objects: vec![PtObject::new(plane(60.0), DMat4::IDENTITY, 1)],
        materials: vec![matte([0.5; 3])],
        lights: vec![sun],
        ..PtScene::default()
    };
    let top = cpu(&floor, &top_camera(5.0, 30.0), &options(W, H, 64));
    let m = mean(&top, W, 24, 18, 40, 30);
    for c in m {
        assert!(near(c, 0.5 * 0.5, 0.01), "{m:?}");
    }
    // A white furnace: a white ball under a sky of 1 shows 1 whatever its roughness.
    for (metallic, roughness) in [(0.0, 1.0), (0.0, 0.4), (1.0, 0.7)] {
        let mut m = matte([1.0; 3]);
        m.metallic = metallic;
        m.roughness = roughness;
        let furnace = PtScene {
            objects: vec![PtObject::new(sphere(1.0), DMat4::IDENTITY, 1)],
            materials: vec![m],
            sky: [1.0; 3],
            ..PtScene::default()
        };
        let cam = PtCamera::look_at(
            DVec3::new(0.0, 0.0, 5.0),
            DVec3::ZERO,
            DVec3::Y,
            20f64.to_radians(),
        );
        let image = cpu(&furnace, &cam, &options(W, H, 128));
        let c = mean(&image, W, 24, 18, 40, 30);
        for v in c {
            assert!(
                v > 0.93 && v < 1.03,
                "metallic {metallic} roughness {roughness}: {c:?}"
            );
        }
    }
}

#[test]
fn a_glowing_ball_is_seen_as_it_glows() {
    let mut glow = matte([0.0; 3]);
    glow.emission = [2.0, 1.0, 0.5];
    let scene = PtScene {
        objects: vec![PtObject::new(sphere(1.0), DMat4::IDENTITY, 1)],
        materials: vec![glow],
        ..PtScene::default()
    };
    let cam = PtCamera::look_at(
        DVec3::new(0.0, 0.0, 5.0),
        DVec3::ZERO,
        DVec3::Y,
        20f64.to_radians(),
    );
    let image = cpu(&scene, &cam, &options(W, H, 4));
    let c = mean(&image, W, 28, 20, 36, 28);
    assert!(
        near(c[0], 2.0, 0.01) && near(c[1], 1.0, 0.01) && near(c[2], 0.5, 0.01),
        "{c:?}"
    );
}

#[test]
fn the_cpu_is_deterministic_and_does_not_depend_on_the_bands() {
    let (scene, camera) = (scene(), camera());
    let mut a = options(W, H, 4);
    a.tile = 7;
    let mut b = a;
    b.tile = 48;
    assert_eq!(cpu(&scene, &camera, &a), cpu(&scene, &camera, &b));
    b.seed = 9;
    assert_ne!(cpu(&scene, &camera, &a), cpu(&scene, &camera, &b));
}

#[test]
fn steps_report_progress_and_snapshots_carry_the_guides() {
    let (scene, camera) = (scene(), camera());
    let mut o = options(W, H, 3);
    o.tile = 16;
    let mut job = CpuRender::begin(&scene, &camera, &o).expect("begin");
    assert_eq!(job.total_steps(), 9, "3 bands of 16 rows, 3 samples");
    assert_eq!(job.samples_done(), 0);
    job.finish();
    assert_eq!(job.samples_done(), 3);
    let snap = job.snapshot();
    assert_eq!((snap.size, snap.samples), ([W, H], 3));
    assert_eq!(snap.color.len(), (W * H) as usize);
    assert!(snap.features.variance.is_some());
    // The floor's pixel (bottom centre) has an upward normal; the sky (top) has none.
    let n = snap.features.normal[(H - 2) as usize * W as usize + 32];
    assert!(n[1] > 0.5, "{n:?}");
    assert_eq!(snap.features.normal[2 * W as usize + 32], [0.0; 3]);
    assert_eq!(job.read_srgb8().len(), (W * H * 4) as usize);
}

#[test]
fn the_limits_name_what_the_cpu_leaves_out() {
    let mut s = PtScene::default();
    assert!(cpu_limits(&s).is_empty());
    s.fog.enabled = true;
    let mut coated = PtMaterial::DEFAULT;
    coated.clearcoat = 0.5;
    s.materials.push(coated);
    assert_eq!(cpu_limits(&s), [CpuLimit::Fog, CpuLimit::SurfaceLayers]);
}

#[test]
fn an_invalid_image_is_refused() {
    let r = CpuRender::begin(&PtScene::default(), &camera(), &options(0, 10, 1));
    assert!(r.is_err());
}

/// Block-wise comparison of two images of the same scene: the mean of each channel, then blocks
/// of 8 x 8 pixels, so the pictures agree everywhere and not just on average.
fn assert_match(name: &str, g: &[[f32; 4]], c: &[[f32; 4]], mean_tol: f32, worst_tol: f32) {
    dump(&format!("{name}-gpu"), g, W);
    dump(&format!("{name}-cpu"), c, W);
    let all = |i: &[[f32; 4]]| mean(i, W, 0, 0, W, H);
    let (mg, mc) = (all(g), all(c));
    for k in 0..3 {
        assert!(near(mc[k], mg[k], 0.02), "{name}: mean {mc:?} vs {mg:?}");
    }
    let (mut worst, mut sum, mut blocks) = (0.0f32, 0.0f32, 0.0f32);
    for by in 0..H / 8 {
        for bx in 0..W / 8 {
            let at = |i: &[[f32; 4]]| mean(i, W, bx * 8, by * 8, bx * 8 + 8, by * 8 + 8);
            let (a, b) = (at(g), at(c));
            for k in 0..3 {
                let e = (a[k] - b[k]).abs() / (a[k].max(b[k]) + 0.02);
                worst = worst.max(e);
                sum += e;
                blocks += 1.0;
            }
        }
    }
    eprintln!(
        "{name}: cpu {mc:?} vs gpu {mg:?}, blocks: worst {worst:.3}, mean {:.4}",
        sum / blocks
    );
    assert!(
        sum / blocks < mean_tol,
        "{name}: mean block error {}",
        sum / blocks
    );
    assert!(worst < worst_tol, "{name}: worst block error {worst}");
}

/// The image of the CPU is the image of the GPU: same scene, same camera, many samples.
#[test]
fn the_cpu_image_matches_the_gpu_image() {
    let Some(gpu) = device() else { return };
    let (scene, camera) = (scene(), camera());
    let o = options(W, H, 512);
    let (g, c) = (render(&gpu, &scene, &camera, &o), cpu(&scene, &camera, &o));
    assert_match("lamps", &g, &c, 0.006, 0.05);
}

/// A coarse ball, a glossy floor seen at a grazing angle and a glowing sheet, under a low sun.
fn grazing(smooth: bool, sheet: bool) -> (PtScene, PtCamera) {
    let mut floor = matte([0.5; 3]);
    floor.roughness = 0.3;
    floor.specular = 0.5;
    let mut ball = matte([0.8, 0.7, 0.6]);
    ball.roughness = 0.6;
    let mut glow = matte([0.0; 3]);
    glow.emission = [4.0, 4.0, 5.0];
    let mut objects = vec![
        PtObject::new(plane(40.0), DMat4::IDENTITY, 1),
        PtObject::new(
            flat(space3d_mesh::primitives::uv_sphere(1.0, 20, 10)),
            DMat4::from_translation(DVec3::new(0.0, 1.0, 0.0)),
            2,
        ),
    ];
    if sheet {
        objects.push(PtObject::new(
            plane(3.0),
            DMat4::from_translation(DVec3::new(-3.0, 1.5, -2.0))
                * DMat4::from_rotation_z(std::f64::consts::FRAC_PI_2),
            3,
        ));
    }
    let scene = PtScene {
        objects,
        materials: vec![floor, ball, glow],
        lights: vec![
            // From the side and low: the terminator of the coarse ball.
            light(
                LightKind::Sun,
                DVec3::ZERO,
                DVec3::new(-1.0, -0.25, -0.3),
                |l| {
                    l.intensity = 1.2;
                    l.size = 1.0;
                },
            ),
            // From ahead and very low: a long glint on the glossy floor (Fresnel at grazing).
            light(
                LightKind::Sun,
                DVec3::ZERO,
                DVec3::new(0.3, -0.1, -1.0),
                |l| {
                    l.intensity = 1.5;
                    l.size = 1.0;
                },
            ),
        ],
        sky: [0.1, 0.12, 0.2],
        smooth_angle: if smooth { 30.0 } else { 0.0 },
        ..PtScene::default()
    };
    let camera = PtCamera::look_at(
        DVec3::new(1.0, 0.7, 7.0),
        DVec3::new(0.0, 0.9, 0.0),
        DVec3::Y,
        45f64.to_radians(),
    );
    (scene, camera)
}

/// A coarse smooth ball under a low sun (the shadow terminator of ADR-0067) and a glossy floor
/// seen at a grazing angle (Fresnel).
#[test]
fn the_cpu_matches_the_gpu_on_smooth_shading_and_grazing_reflections() {
    let Some(gpu) = device() else { return };
    let (scene, camera) = grazing(true, false);
    let o = options(W, H, 2048);
    let (g, c) = (render(&gpu, &scene, &camera, &o), cpu(&scene, &camera, &o));
    assert_match("smooth", &g, &c, 0.005, 0.05);
}

/// A glowing sheet lights the ball and the floor: found by the bounces alone on the CPU, sampled
/// explicitly on the GPU. (With smooth shading the two differ by up to ~8 % on the ball: the
/// GPU's explicit samples may point below a coarse facet, which its bounces never do. The CPU
/// only has the bounces.)
#[test]
fn the_cpu_matches_the_gpu_on_glowing_surfaces() {
    let Some(gpu) = device() else { return };
    let (scene, camera) = grazing(false, true);
    let o = options(W, H, 1024);
    let (g, c) = (render(&gpu, &scene, &camera, &o), cpu(&scene, &camera, &o));
    assert_match("glow", &g, &c, 0.006, 0.05);
}
