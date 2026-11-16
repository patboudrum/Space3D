//! Mirrors and the denoiser's guides: the albedo and normal follow a sharp reflection to the
//! first surface that is not one, so the denoiser keeps the reflected detail instead of blurring
//! it with a plain grey floor.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_pathtracer::{
    DenoiseInput, Denoiser, Features, PathTracer, PtCamera, PtMaterial, PtObject, PtScene,
};

const W: u32 = 192;
const H: u32 = 128;
const FOV: f64 = 45.0;
/// The red ball floats above the mirror; its reflection is the same size, under the floor.
const BALL: DVec3 = DVec3::new(0.0, 1.6, 0.0);

fn red() -> PtMaterial {
    matte([0.85, 0.15, 0.1])
}

fn mirror(rough: f32) -> PtMaterial {
    PtMaterial {
        base_color: [0.9; 3],
        metallic: 1.0,
        roughness: rough,
        specular: 0.5,
        emission: [0.0; 3],
        ..PtMaterial::DEFAULT
    }
}

/// A ball over a floor of the given roughness (0 = mirror), under a bluish sky.
fn scene(floor: PtMaterial, ball: PtMaterial) -> (PtScene, PtCamera) {
    let scene = PtScene {
        objects: vec![
            PtObject::new(sphere(1.0), DMat4::from_translation(BALL), 1),
            PtObject::new(plane(30.0), DMat4::IDENTITY, 2),
        ],
        materials: vec![ball, floor],
        // Lit by the sky alone: a sun, a lamp or an area light seen in the mirror would light the
        // ball through it (a caustic: bright fireflies that no guide can help).
        sky: [0.5, 0.6, 0.8],
        smooth_angle: space3d_pathtracer::DEFAULT_SMOOTH_ANGLE,
        ..PtScene::default()
    };
    let camera = PtCamera::look_at(
        DVec3::new(0.0, 2.0, 7.0),
        DVec3::new(0.0, 0.2, 0.0),
        DVec3::Y,
        FOV.to_radians(),
    );
    (scene, camera)
}

/// The pixel where the camera sees the world point `p` (a pinhole projection, as the tracer's).
fn project(camera: &PtCamera, p: DVec3) -> (u32, u32) {
    let d = p - camera.eye;
    let depth = d.dot(camera.forward);
    let tan = (camera.fov_y / 2.0).tan();
    let ndc_y = d.dot(camera.up) / (depth * tan);
    let ndc_x = d.dot(camera.right) / (depth * tan * f64::from(W) / f64::from(H));
    (
        ((ndc_x + 1.0) / 2.0 * f64::from(W)) as u32,
        ((1.0 - ndc_y) / 2.0 * f64::from(H)) as u32,
    )
}

fn render(
    gpu: &(wgpu::Device, wgpu::Queue),
    scene: &PtScene,
    camera: &PtCamera,
    samples: u32,
    seed: u32,
) -> (Vec<[f32; 4]>, Features) {
    let mut o = options(W, H, samples);
    o.seed = seed;
    let tracer = PathTracer::new(&gpu.0, &gpu.1);
    let mut job = tracer.begin(scene, camera, &o).expect("begin");
    job.finish();
    (job.read_linear().unwrap(), job.read_features().unwrap())
}

/// Mean of a guide over the `r`-pixel box around `(x, y)`.
fn around(guide: &[[f32; 3]], (x, y): (u32, u32), r: u32) -> [f32; 3] {
    let mut sum = [0.0f32; 3];
    let mut n = 0.0;
    for j in y - r..=y + r {
        for i in x - r..=x + r {
            let v = guide[(j * W + i) as usize];
            (0..3).for_each(|k| sum[k] += v[k]);
            n += 1.0;
        }
    }
    sum.map(|s| s / n)
}

fn rmse(a: &[[f32; 4]], b: &[[f32; 4]], r: (u32, u32, u32, u32)) -> f32 {
    let (mut s, mut n) = (0.0f64, 0.0f64);
    for y in r.1..r.3 {
        for x in r.0..r.2 {
            let i = (y * W + x) as usize;
            for c in 0..3 {
                s += f64::from(a[i][c] - b[i][c]).powi(2);
                n += 1.0;
            }
        }
    }
    (s / n).sqrt() as f32
}

#[test]
fn a_mirrors_guides_show_what_it_reflects() {
    let Some(gpu) = device() else { return };
    let (scene, camera) = scene(mirror(0.0), red());
    let (_, f) = render(&gpu, &scene, &camera, 16, 1);
    // The ball's reflection: the ball's red (tinted by the mirror's 0.9) and the ball's normal
    // (mirrored, so it points down at the top of the image of the reflection, not straight up).
    let at = project(&camera, DVec3::new(0.0, -BALL.y, 0.0));
    let a = around(&f.albedo, at, 2);
    // Red 0.85 seen through a 0.9 mirror: tinted by what the mirror returns.
    assert!(
        (0.70..0.82).contains(&a[0]) && a[1] < 0.25 && a[2] < 0.25,
        "albedo {a:?}"
    );
    let n = around(&f.normal, at, 2);
    assert!(
        n[2] > 0.5,
        "the reflected ball's normal faces the camera: {n:?}"
    );
    // The mirror away from the ball reflects the sky: the sky's colour, no normal.
    let far = project(&camera, DVec3::new(6.0, 0.0, -10.0));
    let (a, n) = (around(&f.albedo, far, 2), around(&f.normal, far, 2));
    assert!(a[2] > a[0] && a[2] > 0.3, "the reflected sky: {a:?}");
    assert!(n.iter().all(|v| v.abs() < 0.05), "no surface: {n:?}");
    // The ball itself is untouched.
    let ball = project(&camera, BALL);
    let a = around(&f.albedo, ball, 2);
    assert!(a[0] > 0.75 && a[1] < 0.25, "the ball: {a:?}");
}

#[test]
fn a_matte_or_coated_floor_keeps_its_own_guides() {
    let Some(gpu) = device() else { return };
    let spot = |floor: PtMaterial| {
        let (scene, camera) = scene(floor, red());
        let (_, f) = render(&gpu, &scene, &camera, 32, 1);
        let at = project(&camera, DVec3::new(0.0, -BALL.y, 0.0));
        (around(&f.albedo, at, 2), around(&f.normal, at, 2))
    };
    // Matte ground: its green and its up normal, whatever stands above.
    let (a, n) = spot(matte([0.3, 0.7, 0.3]));
    assert!(a[1] > 0.6 && a[0] < 0.4, "matte {a:?}");
    assert!(n[1] > 0.95, "matte {n:?}");
    // A clear coat over a diffuse base is not a mirror: its guides stay the base's, up.
    let coated = PtMaterial {
        clearcoat: 1.0,
        clearcoat_roughness: 0.0,
        ..matte([0.3, 0.7, 0.3])
    };
    let (a, n) = spot(coated);
    assert!(a[0] < 0.4, "coated {a:?}");
    assert!(n[1] > 0.9, "coated {n:?}");
}

#[test]
fn guides_that_follow_the_mirror_help_the_denoiser() {
    let Some(gpu) = device() else { return };
    // OIDN trusts (and prefilters) its guides; the à-trous filter does not clean them, so the
    // guides' own antialiasing noise would hide the effect. Skipped without an OIDN library.
    let Ok(denoiser) = Denoiser::oidn() else {
        eprintln!("OIDN not installed: skipped");
        return;
    };
    // A checkered ball: its reflection has fine detail that only the guides can tell from noise.
    let checkered = PtMaterial {
        checker: true,
        uv_scale: 3.0,
        ..red()
    };
    let (scene, camera) = scene(mirror(0.0), checkered);
    let (reference, _) = render(&gpu, &scene, &camera, 512, 99);
    let (noisy, features) = render(&gpu, &scene, &camera, 4, 3);
    // What the guides were before: the plain grey floor, normal up, wherever the mirror is.
    let horizon = project(&camera, DVec3::new(0.0, 0.0, -30.0)).1;
    let mut old = Features {
        albedo: features.albedo.clone(),
        normal: features.normal.clone(),
        variance: features.variance.clone(),
    };
    for y in horizon + 1..H {
        for x in 0..W {
            let i = (y * W + x) as usize;
            old.albedo[i] = [0.9; 3];
            old.normal[i] = [0.0, 1.0, 0.0];
        }
    }
    let run = |features: &Features| {
        let input = DenoiseInput {
            size: [W, H],
            color: &noisy,
            features,
        };
        denoiser.run(&input).unwrap().pixels
    };
    let (followed, before) = (run(&features), run(&old));
    dump("dm_reference", &reference, W);
    dump("dm_followed", &followed, W);
    dump("dm_before", &before, W);
    let (cx, cy) = project(&camera, DVec3::new(0.0, -BALL.y, 0.0));
    // The inside of the reflection: the ball's edge is antialiasing, which is not what is tested.
    let region = (cx - 9, cy - 9, cx + 9, cy + 9);
    let (n, a, b) = (
        rmse(&noisy, &reference, region),
        rmse(&followed, &reference, region),
        rmse(&before, &reference, region),
    );
    eprintln!("reflection: noisy {n:.4}, followed {a:.4}, before {b:.4}");
    assert!(a < n * 0.6, "denoising should still help: {a} vs {n}");
    assert!(a < b * 0.9, "following the mirror should help: {a} vs {b}");
}

#[test]
fn cleaned_guides_help_the_builtin_filter_on_a_reflection() {
    let Some(gpu) = device() else { return };
    let checkered = PtMaterial {
        checker: true,
        uv_scale: 3.0,
        ..red()
    };
    let (scene, camera) = scene(mirror(0.0), checkered);
    let (reference, _) = render(&gpu, &scene, &camera, 512, 99);
    let (noisy, features) = render(&gpu, &scene, &camera, 4, 3);
    let run = |prefilter: bool| {
        let input = DenoiseInput {
            size: [W, H],
            color: &noisy,
            features: &features,
        };
        let d = Denoiser::atrous().with_prefilter(prefilter);
        d.run(&input).unwrap().pixels
    };
    let (cleaned, raw) = (run(true), run(false));
    dump("dm_atrous_cleaned", &cleaned, W);
    dump("dm_atrous_raw", &raw, W);
    let (cx, cy) = project(&camera, DVec3::new(0.0, -BALL.y, 0.0));
    let region = (cx - 9, cy - 9, cx + 9, cy + 9);
    let whole = (0, 0, W, H);
    let error = |image: &[[f32; 4]], r| rmse(image, &reference, r);
    let (a, b) = (error(&cleaned, region), error(&raw, region));
    let (whole_a, whole_b) = (error(&cleaned, whole), error(&raw, whole));
    eprintln!(
        "reflection: noisy {:.4}, cleaned {a:.4}, raw {b:.4}; whole image: cleaned {whole_a:.4}, raw {whole_b:.4}",
        error(&noisy, region)
    );
    assert!(a < b * 0.9, "cleaning the guides should help: {a} vs {b}");
    assert!(
        whole_a <= whole_b * 1.02,
        "and not hurt: {whole_a} vs {whole_b}"
    );
}
