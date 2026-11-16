//! Prefiltered guides (OIDN's `cleanAux`): noisy albedo and normal are cleaned before they steer
//! the main filter. Skipped without an OIDN library (`SPACE3D_OIDN_LIB` points at one that is
//! not on the loader's path).

use space3d_pathtracer::{DenoiseInput, Denoiser, Features};

const W: u32 = 160;
const H: u32 = 96;

/// Deterministic noise in `-1..1`.
fn noise(i: u32) -> f32 {
    let w = i.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let w = ((w >> ((w >> 28) + 4)) ^ w).wrapping_mul(277_803_737);
    ((w >> 8) as f32 / 8_388_608.0) - 1.0
}

/// Two flat halves; the colour and both guides carry noise (`guide_noise` is the guides' share).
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

fn rmse(a: &[[f32; 4]], b: &[[f32; 4]]) -> f32 {
    let sum: f32 = a
        .iter()
        .zip(b)
        .flat_map(|(p, q)| (0..3).map(move |c| (p[c] - q[c]).powi(2)))
        .sum();
    (sum / (a.len() * 3) as f32).sqrt()
}

/// The error against the clean image with the prefilter on and off; `None` without OIDN.
fn errors(guide_noise: f32) -> Option<(f32, f32)> {
    let denoiser = Denoiser::oidn().ok()?;
    let (clean, noisy, features) = image(guide_noise);
    let input = DenoiseInput {
        size: [W, H],
        color: &noisy,
        features: &features,
    };
    let run = |d: &Denoiser| rmse(&d.run(&input).unwrap().pixels, &clean);
    Some((
        run(&denoiser.clone().with_prefilter(true)),
        run(&denoiser.with_prefilter(false)),
    ))
}

#[test]
fn prefiltering_noisy_guides_improves_the_result() {
    let Some((with, without)) = errors(0.25) else {
        eprintln!("OIDN not installed: skipped");
        return;
    };
    eprintln!("noisy guides: prefiltered {with:.4}, raw {without:.4}");
    assert!(with < without * 0.9, "{with} vs {without}");
}

#[test]
fn clean_guides_are_trusted_once_prefiltered() {
    let Some((with, without)) = errors(0.0) else {
        eprintln!("OIDN not installed: skipped");
        return;
    };
    eprintln!("clean guides: prefiltered {with:.4}, raw {without:.4}");
    // `cleanAux` tells the main filter to trust the guides: sharper edges than the raw run.
    assert!(with < without * 0.9, "{with} vs {without}");
}

#[test]
fn the_prefilter_is_on_by_default_and_steers_the_builtin_filter_too() {
    assert!(Denoiser::atrous().prefilter);
    let (_, noisy, features) = image(0.25);
    let input = DenoiseInput {
        size: [W, H],
        color: &noisy,
        features: &features,
    };
    let a = Denoiser::atrous().with_prefilter(true).run(&input).unwrap();
    let b = Denoiser::atrous()
        .with_prefilter(false)
        .run(&input)
        .unwrap();
    // The built-in filter cleans the guides itself (see `denoise_guides.rs`).
    assert_ne!(a.pixels, b.pixels);
}
