//! Cleaning the guides for the built-in à-trous filter: noisy albedo and normal are averaged
//! (without crossing a real edge) before they steer the filter.

use space3d_pathtracer::{ATrousParams, DenoiseInput, Denoiser, Features};

const W: u32 = 160;
const H: u32 = 96;

/// Deterministic noise in `-1..1`.
fn noise(i: u32) -> f32 {
    let w = i.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let w = ((w >> ((w >> 28) + 4)) ^ w).wrapping_mul(277_803_737);
    ((w >> 8) as f32 / 8_388_608.0) - 1.0
}

/// Two flat halves (different albedo, normal and lighting); the colour carries noise and both
/// guides carry `guide_noise`.
fn image(guide_noise: f32) -> (Vec<[f32; 4]>, Vec<[f32; 4]>, Features) {
    let (mut clean, mut noisy) = (vec![], vec![]);
    let mut features = Features {
        albedo: vec![],
        normal: vec![],
        variance: None,
    };
    for y in 0..H {
        for x in 0..W {
            let (albedo, normal, light) = if x < W / 2 {
                ([0.9, 0.3, 0.2], [0.0, 1.0, 0.0], 0.3)
            } else {
                ([0.2, 0.3, 0.9], [0.6, 0.8, 0.0], 0.8)
            };
            let c = albedo.map(|a| a * light);
            clean.push([c[0], c[1], c[2], 1.0]);
            let i = (y * W + x) * 3;
            let n = |k: u32, s: f32| noise(i + k) * s;
            noisy.push([c[0] + n(0, 0.08), c[1] + n(1, 0.08), c[2] + n(2, 0.08), 1.0]);
            let g = |v: [f32; 3], k: u32| {
                [
                    v[0] + n(k, guide_noise),
                    v[1] + n(k + 1, guide_noise),
                    v[2] + n(k + 2, guide_noise),
                ]
            };
            features.albedo.push(g(albedo, 1000));
            features.normal.push(g(normal, 2000));
        }
    }
    (clean, noisy, features)
}

fn rmse(a: &[[f32; 4]], b: &[[f32; 4]], columns: std::ops::Range<u32>) -> f32 {
    let (mut s, mut n) = (0.0f32, 0.0f32);
    for y in 0..H {
        for x in columns.clone() {
            let i = (y * W + x) as usize;
            for c in 0..3 {
                s += (a[i][c] - b[i][c]).powi(2);
                n += 1.0;
            }
        }
    }
    (s / n).sqrt()
}

fn run(d: &Denoiser, noisy: &[[f32; 4]], features: &Features) -> Vec<[f32; 4]> {
    let input = DenoiseInput {
        size: [W, H],
        color: noisy,
        features,
    };
    d.run(&input).unwrap().pixels
}

/// The error against the clean image with the prefilter on and off.
fn errors(guide_noise: f32) -> (f32, f32) {
    let (clean, noisy, features) = image(guide_noise);
    let d = Denoiser::atrous();
    let with = run(&d.clone().with_prefilter(true), &noisy, &features);
    let without = run(&d.with_prefilter(false), &noisy, &features);
    (rmse(&with, &clean, 0..W), rmse(&without, &clean, 0..W))
}

#[test]
fn cleaning_noisy_guides_improves_the_result() {
    let (with, without) = errors(0.25);
    eprintln!("noisy guides: cleaned {with:.4}, raw {without:.4}");
    assert!(with < without * 0.8, "{with} vs {without}");
}

#[test]
fn clean_guides_are_left_alone() {
    let (with, without) = errors(0.0);
    eprintln!("clean guides: cleaned {with:.4}, raw {without:.4}");
    assert!(with <= without * 1.05, "{with} vs {without}");
}

#[test]
fn a_real_edge_in_the_guides_stays_sharp() {
    // Lighting 0.3 | 0.8 across the middle column: blending the two sides would show there.
    let (clean, noisy, features) = image(0.1);
    let d = Denoiser::atrous();
    let out = run(&d, &noisy, &features);
    let edge = rmse(&out, &clean, W / 2 - 3..W / 2 + 3);
    let flat = rmse(&out, &clean, 10..W / 2 - 10);
    eprintln!("edge {edge:.4}, flat {flat:.4}");
    assert!(edge < 0.05, "the edge is smeared: {edge}");
}

#[test]
fn switching_it_off_is_the_old_path() {
    let (_, noisy, features) = image(0.25);
    let mut d = Denoiser::atrous();
    let off = run(&d.clone().with_prefilter(false), &noisy, &features);
    d.atrous = ATrousParams {
        guides: None,
        ..ATrousParams::default()
    };
    // No guide settings: the same, whatever `prefilter` says.
    assert_eq!(run(&d.clone().with_prefilter(true), &noisy, &features), off);
    assert_eq!(run(&d, &noisy, &features), off);
}

#[test]
fn not_finite_guides_do_not_spread() {
    let (_, noisy, mut features) = image(0.0);
    let hole = (H / 2 * W + 20) as usize;
    features.albedo[hole] = [f32::NAN, f32::INFINITY, 0.5];
    features.normal[hole] = [f32::NAN; 3];
    let out = run(&Denoiser::atrous(), &noisy, &features);
    assert!(out.iter().all(|p| p.iter().all(|v| v.is_finite())));
}
