//! Choice of the OIDN device: the CPU, a GPU when the library can drive one, and the hand-over
//! to the next device (then to the built-in filter) when one fails.
//!
//! Every test is skipped without an OIDN library (set `SPACE3D_OIDN_LIB` to use one that is not
//! on the loader's path). A test that needs a GPU says so and returns when the library offers
//! none: that is the case of the CI runners and of `llvmpipe`.

use space3d_pathtracer::{Backend, DenoiseInput, Denoised, Denoiser, DevicePolicy, Features};

const W: u32 = 160;
const H: u32 = 96;

/// Deterministic noise in `-1..1`.
fn noise(i: u32) -> f32 {
    let w = i.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let w = ((w >> ((w >> 28) + 4)) ^ w).wrapping_mul(277_803_737);
    ((w >> 8) as f32 / 8_388_608.0) - 1.0
}

/// Two flat halves with different albedo and normals, clean and noisy, plus the guides.
fn image() -> (Vec<[f32; 4]>, Vec<[f32; 4]>, Features) {
    let (mut clean, mut noisy) = (vec![], vec![]);
    let mut features = Features {
        albedo: vec![],
        normal: vec![],
        variance: None,
    };
    for y in 0..H {
        for x in 0..W {
            let left = x < W / 2;
            let (albedo, normal, light) = if left {
                ([0.9, 0.3, 0.2], [0.0, 1.0, 0.0], 0.3)
            } else {
                ([0.2, 0.3, 0.9], [0.6, 0.8, 0.0], 0.8)
            };
            let c = albedo.map(|a| a * light);
            clean.push([c[0], c[1], c[2], 1.0]);
            let i = (y * W + x) * 3;
            let n = |k: u32| noise(i + k) * 0.08;
            noisy.push([c[0] + n(0), c[1] + n(1), c[2] + n(2), 1.0]);
            features.albedo.push(albedo);
            features.normal.push(normal);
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

/// The denoiser on `policy` and the result, or `None` without an OIDN library.
fn denoise(policy: DevicePolicy) -> Option<(Denoiser, Denoised, f32, f32)> {
    let denoiser = Denoiser::oidn().ok()?.with_device(policy);
    let (clean, noisy, features) = image();
    let input = DenoiseInput {
        size: [W, H],
        color: &noisy,
        features: &features,
    };
    let out = denoiser.run(&input).unwrap();
    let (before, after) = (rmse(&noisy, &clean), rmse(&out.pixels, &clean));
    Some((denoiser, out, before, after))
}

#[test]
fn the_cpu_policy_runs_on_the_cpu() {
    let Some((_, out, before, after)) = denoise(DevicePolicy::Cpu) else {
        eprintln!("OIDN not installed: skipped");
        return;
    };
    assert_eq!(out.backend, Backend::Oidn);
    let device = out.device.expect("OIDN names its device");
    assert!(!device.gpu, "{device:?}");
    eprintln!("CPU `{}`: rmse {before:.4} -> {after:.4}", device.name);
    assert!(after < before * 0.5, "{before} -> {after}");
}

#[test]
fn the_cpu_device_is_deterministic() {
    let (Some((_, a, ..)), Some((_, b, ..))) =
        (denoise(DevicePolicy::Cpu), denoise(DevicePolicy::Cpu))
    else {
        return;
    };
    assert_eq!(a.pixels, b.pixels);
}

#[test]
fn the_library_lists_its_devices() {
    let Ok(denoiser) = Denoiser::oidn() else {
        return;
    };
    let devices = denoiser.devices();
    for d in &devices {
        eprintln!("OIDN device `{}` (gpu: {})", d.name, d.gpu);
    }
    // The built-in filter has none to list.
    assert!(Denoiser::atrous().devices().is_empty());
    // An empty list is an old library (< 2.2) or a build without devices, never a duplicate.
    let names: std::collections::HashSet<_> = devices.iter().map(|d| (&d.name, d.gpu)).collect();
    assert_eq!(names.len(), devices.len());
}

#[test]
fn gpu_only_ends_on_a_gpu_or_on_the_built_in_filter() {
    let Some((denoiser, out, before, after)) = denoise(DevicePolicy::Gpu) else {
        return;
    };
    let has_gpu = denoiser.devices().iter().any(|d| d.gpu);
    match &out.device {
        Some(d) => {
            assert!(d.gpu, "{d:?}");
            assert_eq!(out.backend, Backend::Oidn);
            eprintln!("GPU `{}`: rmse {before:.4} -> {after:.4}", d.name);
        }
        None => {
            // No GPU, or one that failed (its error is in the log): the built-in filter.
            assert_eq!(out.backend, Backend::ATrous);
            eprintln!("no usable GPU (listed: {has_gpu}): built-in filter");
        }
    }
    assert!(after < before * 0.6, "{before} -> {after}");
}

#[test]
fn auto_always_ends_on_a_working_device() {
    let Some((denoiser, out, before, after)) = denoise(DevicePolicy::Auto) else {
        return;
    };
    // Whatever the GPUs do (absent, listed but broken, working), OIDN itself still answers:
    // the CPU is the last device of the plan, so the built-in filter is never needed.
    assert_eq!(out.backend, Backend::Oidn, "{:?}", denoiser.devices());
    let device = out.device.unwrap();
    eprintln!(
        "auto -> `{}` (gpu: {}): {before:.4} -> {after:.4}",
        device.name, device.gpu
    );
    assert!(after < before * 0.5, "{before} -> {after}");
}
