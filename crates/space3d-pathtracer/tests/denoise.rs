//! Denoising: the guides the tracer records, the à-trous filter on synthetic noise (error
//! drops, edges and textures survive), and Intel OIDN when its library is installed.

mod common;

use common::*;
use glam::DVec3;
use space3d_mesh::primitives;
use space3d_pathtracer::{
    Backend, DenoiseInput, Denoiser, Features, PathTracer, PtCamera, PtObject, PtScene,
};
use space3d_spacekit::LightKind;

/// Deterministic pseudo-random numbers in `-1..1` (the tests must not depend on a seed source).
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
        let w = ((self.0 >> ((self.0 >> 28) + 4)) ^ self.0).wrapping_mul(277_803_737);
        ((w >> 8) as f32 / 8_388_608.0) - 1.0
    }
}

/// Root mean square error of `a` against `b` over `x0..x1` x `y0..y1`.
fn rmse(a: &[[f32; 4]], b: &[[f32; 4]], w: u32, r: (u32, u32, u32, u32)) -> f32 {
    let (mut s, mut n) = (0.0f64, 0.0f64);
    for y in r.1..r.3 {
        for x in r.0..r.2 {
            let i = (y * w + x) as usize;
            for c in 0..3 {
                s += f64::from(a[i][c] - b[i][c]).powi(2);
                n += 1.0;
            }
        }
    }
    (s / n).sqrt() as f32
}

const W: u32 = 192;
const H: u32 = 128;

/// A clean image (left half lit 0.3 with a red albedo, right half lit 0.8 with a blue one, two
/// normals), its guides, and a noisy copy.
fn synthetic(sigma: f32, lights: [f32; 2]) -> (Vec<[f32; 4]>, Vec<[f32; 4]>, Features) {
    let mut noise = Noise(7);
    let (mut clean, mut noisy) = (vec![], vec![]);
    let mut features = Features {
        albedo: vec![],
        normal: vec![],
        variance: None,
    };
    for _y in 0..H {
        for x in 0..W {
            let left = x < W / 2;
            let (albedo, normal, light) = if left {
                ([0.9, 0.3, 0.2], [0.0, 1.0, 0.0], lights[0])
            } else {
                ([0.2, 0.3, 0.9], [0.6, 0.8, 0.0], lights[1])
            };
            let c = albedo.map(|a| a * light);
            clean.push([c[0], c[1], c[2], 1.0]);
            noisy.push([
                (c[0] + sigma * noise.next()).max(0.0),
                (c[1] + sigma * noise.next()).max(0.0),
                (c[2] + sigma * noise.next()).max(0.0),
                1.0,
            ]);
            features.albedo.push(albedo);
            features.normal.push(normal);
        }
    }
    (clean, noisy, features)
}

fn atrous(noisy: &[[f32; 4]], features: &Features) -> Vec<[f32; 4]> {
    let input = DenoiseInput {
        size: [W, H],
        color: noisy,
        features,
    };
    let out = Denoiser::atrous().run(&input).expect("denoise");
    assert_eq!(out.backend, Backend::ATrous);
    out.pixels
}

#[test]
fn atrous_cuts_the_error_and_the_guides_keep_the_edge() {
    // Two halves with nearly the same luminance but other albedo and normal, and noise that
    // hides the difference in lighting: only the guides tell where the seam is.
    let (clean, noisy, features) = synthetic(0.15, [0.45, 0.65]);
    let out = atrous(&noisy, &features);
    let all = (0, 0, W, H);
    let (before, after) = (rmse(&noisy, &clean, W, all), rmse(&out, &clean, W, all));
    eprintln!("rmse {before:.4} -> {after:.4}");
    assert!(after < before * 0.35, "{before} -> {after}");
    let seam = (W / 2 - 3, 8, W / 2 + 3, H - 8);
    let guided = rmse(&out, &clean, W, seam);
    // Same pixels, guides that say "one flat surface": the two halves bleed into each other.
    let flat = Features {
        albedo: vec![[0.5; 3]; features.albedo.len()],
        normal: vec![[0.0, 1.0, 0.0]; features.normal.len()],
        variance: None,
    };
    let blind = rmse(&atrous(&noisy, &flat), &clean, W, seam);
    eprintln!("seam: guided {guided:.4}, without guides {blind:.4}");
    assert!(guided < 0.06, "{guided}");
    assert!(blind > guided * 1.5, "{blind} vs {guided}");
}

#[test]
fn the_normal_guide_keeps_a_subtle_edge() {
    // One albedo everywhere (demodulation cannot help) and a step in lighting of about one
    // noise deviation: the seam is only visible in the normal.
    let mut noise = Noise(5);
    let (mut clean, mut noisy) = (vec![], vec![]);
    let (mut normal, mut flat) = (vec![], vec![]);
    for _y in 0..H {
        for x in 0..W {
            let (light, n) = if x < W / 2 {
                (0.35, [0.0, 1.0, 0.0])
            } else {
                (0.5, [0.8, 0.6, 0.0])
            };
            clean.push([light, light, light, 1.0]);
            noisy.push([0, 1, 2].map(|_| (light + 0.15 * noise.next()).max(0.0)));
            normal.push(n);
            flat.push([0.0, 1.0, 0.0]);
        }
    }
    let noisy: Vec<[f32; 4]> = noisy.iter().map(|c| [c[0], c[1], c[2], 1.0]).collect();
    let n = (W * H) as usize;
    let guided = Features {
        albedo: vec![[0.5; 3]; n],
        normal,
        variance: None,
    };
    let blind = Features {
        albedo: vec![[0.5; 3]; n],
        normal: flat,
        variance: None,
    };
    let seam = (W / 2 - 3, 8, W / 2 + 3, H - 8);
    let g = rmse(&atrous(&noisy, &guided), &clean, W, seam);
    let b = rmse(&atrous(&noisy, &blind), &clean, W, seam);
    eprintln!("seam: with normals {g:.4}, without {b:.4}");
    assert!(g < b * 0.6, "{g} vs {b}");
}

#[test]
fn atrous_keeps_a_texture_only_through_the_albedo() {
    // A fine checker on constant light: only the albedo tells it from noise.
    let mut noise = Noise(11);
    let (mut clean, mut noisy) = (vec![], vec![]);
    let mut features = Features {
        albedo: vec![],
        normal: vec![],
        variance: None,
    };
    for y in 0..H {
        for x in 0..W {
            let a = if (x / 2 + y / 2) % 2 == 0 { 0.9 } else { 0.25 };
            let c = a * 0.6;
            clean.push([c, c, c, 1.0]);
            noisy.push([(c + 0.12 * noise.next()).max(0.0); 3].map(|v| v).to_vec());
            features.albedo.push([a; 3]);
            features.normal.push([0.0, 1.0, 0.0]);
        }
    }
    let noisy: Vec<[f32; 4]> = noisy.iter().map(|v| [v[0], v[1], v[2], 1.0]).collect();
    let guided = atrous(&noisy, &features);
    // The same pixels, told that the surface is plain: the checker is now just a signal.
    let plain = Features {
        albedo: vec![[0.5; 3]; features.albedo.len()],
        normal: features.normal.clone(),
        variance: None,
    };
    let blind = atrous(&noisy, &plain);
    let all = (0, 0, W, H);
    let (g, b) = (rmse(&guided, &clean, W, all), rmse(&blind, &clean, W, all));
    eprintln!(
        "noisy {:.4}, guided {g:.4}, without albedo {b:.4}",
        rmse(&noisy, &clean, W, all)
    );
    assert!(g < 0.04, "guided {g}");
    assert!(b > g * 1.8, "the albedo should matter: {g} vs {b}");
}

#[test]
fn atrous_ignores_non_finite_samples_and_is_deterministic() {
    let (_, mut noisy, features) = synthetic(0.1, [0.3, 0.8]);
    noisy[500] = [f32::NAN, f32::INFINITY, -3.0, 1.0];
    let a = atrous(&noisy, &features);
    assert!(
        a.iter()
            .all(|p| p.iter().all(|v| v.is_finite() && *v >= 0.0))
    );
    assert_eq!(a, atrous(&noisy, &features));
}

#[test]
fn a_size_mismatch_is_an_error() {
    let (_, noisy, features) = synthetic(0.1, [0.3, 0.8]);
    let input = DenoiseInput {
        size: [W + 1, H],
        color: &noisy,
        features: &features,
    };
    assert!(Denoiser::atrous().run(&input).is_err());
}

/// A sphere on a plane under a sun, in a bluish sky.
fn scene() -> (PtScene, PtCamera) {
    let ball = flat(primitives::uv_sphere(1.0, 32, 16));
    let ground = plane(20.0);
    let scene = PtScene {
        objects: vec![
            PtObject::new(ball, glam::DMat4::from_translation(DVec3::Y), 1),
            PtObject::new(ground, glam::DMat4::IDENTITY, 2),
        ],
        materials: vec![matte([0.8, 0.2, 0.2]), matte([0.3, 0.7, 0.3])],
        lights: vec![light(
            LightKind::Sun,
            DVec3::ZERO,
            DVec3::new(-0.5, -0.8, -0.3),
            |l| {
                l.intensity = 2.0;
                l.size = 0.6;
            },
        )],
        sky: [0.3, 0.4, 0.6],
        smooth_angle: space3d_pathtracer::DEFAULT_SMOOTH_ANGLE,
        ..PtScene::default()
    };
    let camera = PtCamera::look_at(
        DVec3::new(0.0, 2.5, 5.0),
        DVec3::new(0.0, 0.8, 0.0),
        DVec3::Y,
        45f64.to_radians(),
    );
    (scene, camera)
}

fn render_with_features(
    gpu: &(wgpu::Device, wgpu::Queue),
    samples: u32,
    seed: u32,
) -> (Vec<[f32; 4]>, Features) {
    let (scene, camera) = scene();
    let mut o = options(W, H, samples);
    o.seed = seed;
    let tracer = PathTracer::new(&gpu.0, &gpu.1);
    let mut job = tracer.begin(&scene, &camera, &o).expect("begin");
    job.finish();
    (job.read_linear().unwrap(), job.read_features().unwrap())
}

#[test]
fn the_tracer_records_albedo_and_normal_of_the_first_hit() {
    let Some(gpu) = device() else { return };
    let (_, f) = render_with_features(&gpu, 16, 1);
    let at = |x: u32, y: u32| (y * W + x) as usize;
    // Top of the image: sky. Its albedo is the sky colour, with no normal.
    let sky = f.albedo[at(W / 2, 2)];
    assert!((sky[2] - 0.6).abs() < 0.02 && sky[0] < 0.35, "{sky:?}");
    assert_eq!(f.normal[at(W / 2, 2)], [0.0; 3]);
    // Bottom: the green ground, normal up.
    let g = f.albedo[at(W / 2, H - 2)];
    assert!((g[1] - 0.7).abs() < 0.02 && g[0] < 0.35, "{g:?}");
    let n = f.normal[at(W / 2, H - 2)];
    assert!(n[1] > 0.99, "{n:?}");
    // The red ball is round: the normal at its centre faces the camera, not up.
    let c = at(W / 2, H * 11 / 25);
    let (a, n) = (f.albedo[c], f.normal[c]);
    assert!(a[0] > 0.75 && a[1] < 0.25, "{a:?}");
    assert!(
        n[2] > 0.5 && (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() > 0.9,
        "{n:?}"
    );
}

#[test]
fn denoising_a_real_render_beats_the_noisy_one() {
    let Some(gpu) = device() else { return };
    let (reference, _) = render_with_features(&gpu, 512, 99);
    let (noisy, features) = render_with_features(&gpu, 4, 3);
    let input = DenoiseInput {
        size: [W, H],
        color: &noisy,
        features: &features,
    };
    let out = Denoiser::atrous().run(&input).unwrap().pixels;
    dump("dn_reference", &reference, W);
    dump("dn_noisy", &noisy, W);
    dump("dn_atrous", &out, W);
    let all = (0, 0, W, H);
    let (before, after) = (
        rmse(&noisy, &reference, W, all),
        rmse(&out, &reference, W, all),
    );
    let ground = (0, 100, 60, H);
    let (g0, g1) = (
        rmse(&noisy, &reference, W, ground),
        rmse(&out, &reference, W, ground),
    );
    eprintln!("ground {g0:.4} -> {g1:.4}");
    assert!(g1 < g0 * 0.4, "ground {g0} -> {g1}");
    eprintln!("4 spp vs 512 spp: rmse {before:.4} -> {after:.4}");
    assert!(after < before * 0.9, "{before} -> {after}");
}

#[test]
fn oidn_denoises_when_its_library_is_installed() {
    let Ok(denoiser) = Denoiser::oidn() else {
        eprintln!("OIDN not installed (set SPACE3D_OIDN_LIB): skipped");
        return;
    };
    let Some(gpu) = device() else { return };
    let (reference, _) = render_with_features(&gpu, 512, 99);
    let (noisy, features) = render_with_features(&gpu, 4, 3);
    let input = DenoiseInput {
        size: [W, H],
        color: &noisy,
        features: &features,
    };
    let out = denoiser.run(&input).unwrap();
    assert_eq!(out.backend, Backend::Oidn);
    let all = (0, 0, W, H);
    let (before, oidn) = (
        rmse(&noisy, &reference, W, all),
        rmse(&out.pixels, &reference, W, all),
    );
    let built_in = Denoiser::atrous().run(&input).unwrap().pixels;
    eprintln!(
        "rmse noisy {before:.4}, OIDN {oidn:.4}, built-in {:.4}",
        rmse(&built_in, &reference, W, all)
    );
    assert!(oidn < before * 0.8, "{before} -> {oidn}");
}

#[test]
fn auto_falls_back_without_oidn() {
    // A library path that does not exist: `oidn()` fails, `auto()` still gives a denoiser that
    // runs. (Skipped when the variable is already set by the caller to a working library.)
    if std::env::var_os("SPACE3D_OIDN_LIB").is_some() {
        return;
    }
    let d = Denoiser::auto();
    let (_, noisy, features) = synthetic(0.1, [0.3, 0.8]);
    let input = DenoiseInput {
        size: [W, H],
        color: &noisy,
        features: &features,
    };
    let out = d.run(&input).unwrap();
    assert_eq!(out.backend, d.backend());
}
