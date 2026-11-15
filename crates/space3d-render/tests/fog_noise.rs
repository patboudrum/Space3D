//! Headless GPU tests of the patchy haze in the viewport: no noise = the plain fog bit for bit,
//! the noisy sky matches a CPU quadrature of the same `FogNoise::factor`, and the seed and the
//! depth of the noise change the picture the way they should.

mod common;

use common::*;
use glam::DVec3;
use space3d_render::{Camera, ViewportRenderer};
use space3d_spacekit::{FogNoise, FogParams};

const EYE_Y: f64 = 2.0;

fn camera() -> Camera {
    Camera {
        target: DVec3::new(0.0, EYE_Y, 0.0),
        yaw: 0.0,
        pitch: 0.0,
        ..Camera::default()
    }
}

struct Rig {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: ViewportRenderer,
}

impl Rig {
    fn new() -> Option<Self> {
        let Some((device, queue)) = device() else {
            eprintln!("no GPU adapter available; skipping");
            return None;
        };
        let renderer = renderer_with_cube(&device, &queue);
        Some(Self {
            device,
            queue,
            renderer,
        })
    }

    fn shoot(&mut self, fog: &FogParams) -> Vec<u8> {
        self.renderer.set_fog(fog);
        self.renderer.render(&camera(), &[]);
        read_rgba(
            &self.device,
            &self.queue,
            self.renderer.color_texture().unwrap(),
        )
    }
}

/// A red haze that thins out with altitude, seen level: the sky above the horizon crosses a
/// moderate optical depth (about 0.3 / `dir.y`), so the noise matters.
fn haze(noise: FogNoise) -> FogParams {
    FogParams {
        enabled: true,
        color: [1.0, 0.0, 0.0],
        visibility: 400.0,
        height: 30.0,
        base: 0.0,
        glow: 0.0,
        sky: 1.0,
        rays: 0.0,
        noise,
    }
}

fn clouds(amount: f32, seed: u32) -> FogNoise {
    FogNoise {
        amount,
        scale: 15.0,
        octaves: 3,
        seed,
    }
}

fn to_linear(byte: u8) -> f64 {
    let c = f64::from(byte) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// The sky pixels the tests look at: above the horizon, away from the grid. Every third one.
fn sky_pixels() -> Vec<(u32, u32)> {
    (4..H / 2 - 3)
        .step_by(3)
        .flat_map(|y| (0..W).step_by(3).map(move |x| (x, y)))
        .collect()
}

/// Direction of the camera ray through the centre of a pixel (level camera looking down -Z).
fn ray(x: u32, y: u32) -> DVec3 {
    let tan = (camera().fov_y * 0.5).tan();
    let ndc_x = (f64::from(x) + 0.5) / f64::from(W) * 2.0 - 1.0;
    let ndc_y = 1.0 - (f64::from(y) + 0.5) / f64::from(H) * 2.0;
    DVec3::new(ndc_x * tan * f64::from(W) / f64::from(H), ndc_y * tan, -1.0).normalize()
}

/// Share of the light the haze hides on a ray to the sky, by quadrature of the density with the
/// noise factor of the CPU reference.
fn hidden_by_cpu(fog: &FogParams, dir: DVec3) -> f64 {
    let eye = camera().eye();
    let sigma = fog.density_at(eye.y);
    let (step, mut tau) = (1.0, 0.0);
    for i in 0..2000 {
        let s = (f64::from(i) + 0.5) * step;
        let at = eye + dir * s;
        let density = sigma * (-(at.y - eye.y) / f64::from(fog.height)).exp();
        tau += density * f64::from(fog.noise.factor(at.to_array())) * step;
    }
    1.0 - (-tau).exp()
}

fn mean_hidden(img: &[u8]) -> f64 {
    let pixels = sky_pixels();
    let sum: f64 = pixels
        .iter()
        .map(|&(x, y)| to_linear(pixel(img, x, y)[0]))
        .sum();
    sum / pixels.len() as f64
}

#[test]
fn no_noise_is_the_plain_fog_whatever_the_other_settings() {
    let Some(mut rig) = Rig::new() else { return };
    let plain = rig.shoot(&haze(FogNoise::default()));
    let idle = FogNoise {
        amount: 0.0,
        scale: 3.0,
        octaves: 5,
        seed: 99,
    };
    assert_eq!(changed_pixels(&plain, &rig.shoot(&haze(idle))), 0);
    // The plain fog does something visible here, so the test above compares something.
    assert!(mean_hidden(&plain) > 0.2);
}

#[test]
fn the_noisy_sky_matches_the_cpu_quadrature() {
    let Some(mut rig) = Rig::new() else { return };
    for amount in [0.5, 1.0] {
        let fog = haze(clouds(amount, 3));
        let img = rig.shoot(&fog);
        let got = mean_hidden(&img);
        let pixels = sky_pixels();
        let expected: f64 = pixels
            .iter()
            .map(|&(x, y)| hidden_by_cpu(&fog, ray(x, y)))
            .sum::<f64>()
            / pixels.len() as f64;
        assert!(
            (got - expected).abs() < 0.03,
            "amount {amount}: {got:.4} vs {expected:.4}"
        );
        // Pixel by pixel too: the jitter of the steps leaves some grain, but the clouds are
        // where the quadrature puts them (the plain fog would be far off).
        let plain = haze(FogNoise::default());
        let (mut grain, mut flat) = (0.0, 0.0);
        for &(x, y) in &pixels {
            let shot = to_linear(pixel(&img, x, y)[0]);
            grain += (shot - hidden_by_cpu(&fog, ray(x, y))).abs();
            flat += (shot - hidden_by_cpu(&plain, ray(x, y))).abs();
        }
        let n = pixels.len() as f64;
        eprintln!(
            "amount {amount}: grain {:.4}, plain {:.4}",
            grain / n,
            flat / n
        );
        assert!(grain < 0.5 * flat, "amount {amount}: {grain} vs {flat}");
    }
}

#[test]
fn the_clouds_vary_the_haze_and_the_seed_moves_them() {
    let Some(mut rig) = Rig::new() else { return };
    let plain = rig.shoot(&haze(FogNoise::default()));
    let cloudy = rig.shoot(&haze(clouds(1.0, 3)));
    let again = rig.shoot(&haze(clouds(1.0, 3)));
    let other = rig.shoot(&haze(clouds(1.0, 4)));
    assert!(changed_pixels(&plain, &cloudy) > 500);
    assert!(changed_pixels(&cloudy, &other) > 300);
    // Nothing random from one frame to the next: the same settings give the same picture.
    assert_eq!(changed_pixels(&cloudy, &again), 0);
    // The haze is patchier: the pixels of a row differ more than in the plain fog.
    let spread = |img: &[u8]| {
        let row: Vec<f64> = (0..W)
            .map(|x| to_linear(pixel(img, x, H / 2 - 8)[0]))
            .collect();
        let mean = row.iter().sum::<f64>() / row.len() as f64;
        row.iter().map(|v| (v - mean).abs()).sum::<f64>() / row.len() as f64
    };
    assert!(
        spread(&cloudy) > 1.8 * spread(&plain),
        "{} {}",
        spread(&cloudy),
        spread(&plain)
    );
}

#[test]
fn a_noisy_fog_never_breaks_the_image() {
    let Some(mut rig) = Rig::new() else { return };
    for (visibility, height, base) in [(0.1, 0.1, -1e9), (1e3, 25.0, 0.0), (1e9, 1e9, 1e9)] {
        let fog = FogParams {
            visibility,
            height,
            base,
            glow: 2.0,
            ..haze(clouds(1.0, 7))
        };
        let img = rig.shoot(&fog);
        assert!(img.chunks(4).all(|p| p[3] == 255), "{fog:?}");
    }
}
