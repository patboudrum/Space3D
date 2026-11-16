//! The variance the tracer records for each pixel (from its own samples) and what the built-in
//! filter does with it instead of guessing the noise level from the neighbours.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_mesh::primitives;
use space3d_pathtracer::{
    ATrousParams, DenoiseInput, Denoiser, Features, PathTracer, PtCamera, PtObject, PtScene,
};
use space3d_spacekit::LightKind;

const W: u32 = 96;
const H: u32 = 64;

/// A ball on a plane under a small sun: a soft, noisy shadow and a flat sky above.
fn scene() -> (PtScene, PtCamera) {
    let scene = PtScene {
        objects: vec![
            PtObject::new(
                flat(primitives::uv_sphere(1.0, 32, 16)),
                DMat4::from_translation(DVec3::Y),
                1,
            ),
            PtObject::new(plane(20.0), DMat4::IDENTITY, 2),
        ],
        materials: vec![matte([0.8, 0.2, 0.2]), matte([0.3, 0.7, 0.3])],
        lights: vec![light(
            LightKind::Sun,
            DVec3::ZERO,
            DVec3::new(-0.5, -0.8, -0.3),
            |l| {
                l.intensity = 2.0;
                l.size = 3.0;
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

fn render(gpu: &(wgpu::Device, wgpu::Queue), samples: u32, seed: u32) -> (Vec<[f32; 4]>, Features) {
    let (scene, camera) = scene();
    let mut o = options(W, H, samples);
    o.seed = seed;
    let tracer = PathTracer::new(&gpu.0, &gpu.1);
    let mut job = tracer.begin(&scene, &camera, &o).expect("begin");
    job.finish();
    (job.read_linear().unwrap(), job.read_features().unwrap())
}

fn luma(c: [f32; 4]) -> f64 {
    f64::from(0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2])
}

#[test]
fn the_recorded_variance_is_the_variance_of_the_mean() {
    let Some(gpu) = device() else { return };
    // One sample says nothing about the spread.
    assert!(render(&gpu, 1, 1).1.variance.is_none());
    // The same picture with many seeds: the spread of a pixel's mean between runs is what the
    // variance recorded in each run estimates.
    const RUNS: usize = 12;
    let mut means = vec![vec![]; (W * H) as usize];
    let mut recorded = vec![0.0f64; (W * H) as usize];
    for seed in 0..RUNS as u32 {
        let (image, features) = render(&gpu, 8, 10 + seed);
        let v = features.variance.expect("variance with 8 samples");
        assert_eq!(v.len(), (W * H) as usize);
        for (i, px) in image.iter().enumerate() {
            means[i].push(luma(*px));
            recorded[i] += f64::from(v[i]) / RUNS as f64;
        }
    }
    let empirical = |i: usize| {
        let m = means[i].iter().sum::<f64>() / RUNS as f64;
        means[i].iter().map(|x| (x - m).powi(2)).sum::<f64>() / (RUNS - 1) as f64
    };
    let at = |x: u32, y: u32| (y * W + x) as usize;
    // The penumbra and the lit ground: the sums over bands, where noise is plentiful.
    for (name, band) in [
        ("lit ground", (0, H - 10, 20, H)),
        (
            "sun-lit ball",
            (W / 2 - 6, H * 2 / 5 - 6, W / 2 + 6, H * 2 / 5 + 6),
        ),
    ] {
        let (mut e, mut r) = (0.0, 0.0);
        for y in band.1..band.3 {
            for x in band.0..band.2 {
                e += empirical(at(x, y));
                r += recorded[at(x, y)];
            }
        }
        eprintln!(
            "{name}: spread between runs {e:.5}, recorded {r:.5}, ratio {:.3}",
            r / e
        );
        assert!(
            e > 0.0 && (0.88..1.06).contains(&(r / e)),
            "{name}: {e} vs {r}"
        );
    }
    // The sky has no noise at all: no variance either.
    let sky: f64 = (0..W).map(|x| recorded[at(x, 1)]).sum();
    assert!(sky < 1e-6, "{sky}");
}

/// A step of lighting, `step` high, under noise of amplitude `amp` (so a variance of `amp² / 3`),
/// one albedo and one normal: only the lighting can tell where the edge is.
fn step_edge(step: f32, amp: f32, variance: bool) -> (Vec<[f32; 4]>, Vec<[f32; 4]>, Features) {
    let mut seed = 11u32;
    let mut next = move || {
        seed = seed.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
        let w = ((seed >> ((seed >> 28) + 4)) ^ seed).wrapping_mul(277_803_737);
        ((w >> 8) as f32 / 8_388_608.0) - 1.0
    };
    let (mut clean, mut noisy) = (vec![], vec![]);
    for _y in 0..H {
        for x in 0..W {
            let l = if x < W / 2 { 0.4 } else { 0.4 + step };
            clean.push([l, l, l, 1.0]);
            noisy.push([0, 1, 2].map(|_| (l + amp * next()).max(0.0)));
        }
    }
    let noisy: Vec<[f32; 4]> = noisy.iter().map(|c| [c[0], c[1], c[2], 1.0]).collect();
    let n = (W * H) as usize;
    let features = Features {
        albedo: vec![[1.0; 3]; n],
        normal: vec![[0.0, 1.0, 0.0]; n],
        variance: variance.then(|| vec![amp * amp / 3.0; n]),
    };
    (clean, noisy, features)
}

fn run(noisy: &[[f32; 4]], features: &Features, sample_variance: bool) -> Vec<[f32; 4]> {
    let mut d = Denoiser::atrous();
    d.atrous = ATrousParams {
        sample_variance,
        ..ATrousParams::default()
    };
    d.run(&DenoiseInput {
        size: [W, H],
        color: noisy,
        features,
    })
    .unwrap()
    .pixels
}

fn rmse_in(a: &[[f32; 4]], b: &[[f32; 4]], x0: u32, x1: u32) -> f32 {
    let (mut s, mut n) = (0.0f64, 0.0f64);
    for y in 0..H {
        for x in x0..x1 {
            let i = (y * W + x) as usize;
            s += (0..3)
                .map(|c| f64::from(a[i][c] - b[i][c]).powi(2))
                .sum::<f64>();
            n += 3.0;
        }
    }
    (s / n).sqrt() as f32
}

#[test]
fn the_known_noise_level_keeps_an_edge_that_a_neighbour_estimate_blurs() {
    // The neighbours of an edge differ by the step, which the 3 x 3 estimate takes for noise: the
    // filter then lets the two sides bleed. The recorded variance knows better.
    let (clean, noisy, features) = step_edge(0.2, 0.05, true);
    let seam = (W / 2 - 4, W / 2 + 4);
    let with = rmse_in(&run(&noisy, &features, true), &clean, seam.0, seam.1);
    let without = rmse_in(&run(&noisy, &features, false), &clean, seam.0, seam.1);
    let none = rmse_in(&noisy, &clean, seam.0, seam.1);
    eprintln!("at the edge: noisy {none:.4}, neighbour estimate {without:.4}, recorded {with:.4}");
    assert!(with < without * 0.8, "{with} vs {without}");
    // Away from the edge the noise is still cut.
    let far = rmse_in(&run(&noisy, &features, true), &clean, 8, 30);
    assert!(far < rmse_in(&noisy, &clean, 8, 30) * 0.3, "{far}");
}

#[test]
fn without_a_recorded_variance_the_estimate_is_the_neighbours() {
    let (_, noisy, with) = step_edge(0.2, 0.05, true);
    let (_, _, without) = step_edge(0.2, 0.05, false);
    assert_eq!(
        run(&noisy, &without, true),
        run(&noisy, &with, false),
        "no variance = the neighbour estimate"
    );
    assert_ne!(run(&noisy, &with, true), run(&noisy, &with, false));
}

#[test]
fn a_variance_of_the_wrong_size_is_an_error() {
    let (_, noisy, mut features) = step_edge(0.2, 0.05, true);
    features.variance.as_mut().unwrap().pop();
    let input = DenoiseInput {
        size: [W, H],
        color: &noisy,
        features: &features,
    };
    assert!(Denoiser::atrous().run(&input).is_err());
}

#[test]
fn a_real_render_is_denoised_at_least_as_well_with_the_recorded_variance() {
    let Some(gpu) = device() else { return };
    let (reference, _) = render(&gpu, 512, 99);
    let (noisy, features) = render(&gpu, 4, 3);
    let (with, without) = (run(&noisy, &features, true), run(&noisy, &features, false));
    dump("dv_reference", &reference, W);
    dump("dv_recorded", &with, W);
    dump("dv_neighbours", &without, W);
    let (n, w, wo) = (
        rmse_in(&noisy, &reference, 0, W),
        rmse_in(&with, &reference, 0, W),
        rmse_in(&without, &reference, 0, W),
    );
    eprintln!("4 spp vs 512 spp: noisy {n:.4}, neighbours {wo:.4}, recorded {w:.4}");
    for (name, a, b) in [
        ("left", 0, W / 3),
        ("mid", W / 3, 2 * W / 3),
        ("right", 2 * W / 3, W),
    ] {
        eprintln!(
            "  {name}: noisy {:.4}, neighbours {:.4}, recorded {:.4}",
            rmse_in(&noisy, &reference, a, b),
            rmse_in(&without, &reference, a, b),
            rmse_in(&with, &reference, a, b)
        );
    }
    // At 4 samples the gain is small (each pixel's own estimate is itself noisy): the point is
    // that it is no worse, and clearly better at edges (the synthetic test above).
    assert!(w < n * 0.97, "{n} -> {w}");
    assert!(w < wo * 1.03, "recorded {w} vs neighbours {wo}");
}
