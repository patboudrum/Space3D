//! Edge-avoiding à-trous wavelet filter (Dammertz et al. 2010) guided by albedo and normal.
//!
//! The radiance is first divided by the albedo, so the filter smooths the *lighting* and the
//! texture (checkers, panel lines, windows) is put back untouched afterwards. Each of the
//! passes blurs with a 5 x 5 kernel whose taps are `2^pass` pixels apart; a tap counts less
//! when its normal or albedo differs, or when its lighting differs by more than the local noise
//! (the variance of each pixel's own samples when the tracer recorded it, else an estimate from
//! the 3 x 3 neighbours; the passes smooth it along with the colour).

use super::DenoiseInput;
use super::guides::{self, GuideParams};

/// Settings of the filter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ATrousParams {
    /// Number of passes (the reach doubles each time: 5 passes cover ±31 pixels).
    pub passes: u32,
    /// How many local standard deviations of lighting a tap may differ by before it is ignored.
    pub sigma_color: f32,
    /// Normal difference (length of the vector difference) at which a tap's weight is 1/e.
    pub sigma_normal: f32,
    /// Same for the albedo.
    pub sigma_albedo: f32,
    /// Take the noise level from the variance of each pixel's own samples when the guides carry
    /// it ([`crate::Features::variance`]); otherwise, or when false, estimate it from the 3 x 3
    /// neighbours.
    pub sample_variance: bool,
    /// Clean the albedo and normal guides first (see `guides.rs`), when the caller asks for the
    /// prefilter ([`crate::Denoiser::prefilter`]); `None` compares the guides as they come.
    pub guides: Option<GuideParams>,
}

impl Default for ATrousParams {
    fn default() -> Self {
        Self {
            passes: 5,
            sigma_color: 2.0,
            sigma_normal: 0.25,
            sigma_albedo: 0.15,
            sample_variance: true,
            guides: Some(GuideParams::default()),
        }
    }
}

/// The B3-spline kernel.
const KERNEL: [f32; 5] = [1.0 / 16.0, 1.0 / 4.0, 3.0 / 8.0, 1.0 / 4.0, 1.0 / 16.0];

/// Albedo below this is treated as this when dividing (an emitter or a black surface).
const MIN_ALBEDO: f32 = 0.02;

fn luma(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

fn dist2(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]) * (a[i] - b[i])).sum()
}

/// Runs `work(first_row, rows)` on bands of rows, one thread each, filling `out`.
pub(super) fn par_rows<T: Send>(
    out: &mut [T],
    width: usize,
    work: impl Fn(usize, &mut [T]) + Sync,
) {
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let rows = out.len() / width.max(1);
    let band = rows.div_ceil(threads).max(1);
    std::thread::scope(|s| {
        for (k, chunk) in out.chunks_mut(band * width).enumerate() {
            let work = &work;
            s.spawn(move || work(k * band, chunk));
        }
    });
}

/// Variance of the lighting's luminance around each pixel (3 x 3), a first noise estimate.
fn local_variance(light: &[[f32; 3]], w: usize, h: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; w * h];
    par_rows(&mut out, w, |y0, rows| {
        for (j, row) in rows.chunks_mut(w).enumerate() {
            let y = y0 + j;
            for (x, v) in row.iter_mut().enumerate() {
                let (mut s, mut s2, mut n) = (0.0f32, 0.0f32, 0.0f32);
                for yy in y.saturating_sub(1)..(y + 2).min(h) {
                    for xx in x.saturating_sub(1)..(x + 2).min(w) {
                        let l = luma(light[yy * w + xx]);
                        s += l;
                        s2 += l * l;
                        n += 1.0;
                    }
                }
                *v = (s2 / n - (s / n) * (s / n)).max(0.0);
            }
        }
    });
    out
}

/// Mean of a scalar field over the `(2 * radius + 1)` square around each pixel.
fn box_mean(field: &[f32], w: usize, h: usize, radius: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; w * h];
    par_rows(&mut out, w, |y0, rows| {
        for (j, row) in rows.chunks_mut(w).enumerate() {
            let y = y0 + j;
            for (x, v) in row.iter_mut().enumerate() {
                let (mut s, mut n) = (0.0f32, 0.0f32);
                for yy in y.saturating_sub(radius)..(y + radius + 1).min(h) {
                    for xx in x.saturating_sub(radius)..(x + radius + 1).min(w) {
                        s += field[yy * w + xx];
                        n += 1.0;
                    }
                }
                *v = s / n;
            }
        }
    });
    out
}

/// One pass: the new lighting and the new variance.
fn pass(
    light: &[[f32; 3]],
    var: &[f32],
    input: &DenoiseInput,
    guides: (&[[f32; 3]], &[[f32; 3]]),
    step: usize,
    p: &ATrousParams,
) -> (Vec<[f32; 3]>, Vec<f32>) {
    let (w, h) = (input.size[0] as usize, input.size[1] as usize);
    let (albedo, normal) = guides;
    // The variance a tap is judged against is itself smoothed (3 x 3) to be less noisy.
    let smooth = box_mean(var, w, h, 1);
    let inv_n = 1.0 / (p.sigma_normal * p.sigma_normal);
    let inv_a = 1.0 / (p.sigma_albedo * p.sigma_albedo);
    let mut out = vec![([0.0f32; 3], 0.0f32); w * h];
    par_rows(&mut out, w, |y0, rows| {
        for (j, row) in rows.chunks_mut(w).enumerate() {
            let y = y0 + j;
            for (x, o) in row.iter_mut().enumerate() {
                let i = y * w + x;
                let sigma = p.sigma_color * smooth[i].sqrt() + 1e-3;
                let (mut sum, mut wsum, mut w2var) = ([0.0f32; 3], 0.0f32, 0.0f32);
                for (ky, ky_w) in KERNEL.iter().enumerate() {
                    let yy = y as isize + (ky as isize - 2) * step as isize;
                    if yy < 0 || yy >= h as isize {
                        continue;
                    }
                    for (kx, kx_w) in KERNEL.iter().enumerate() {
                        let xx = x as isize + (kx as isize - 2) * step as isize;
                        if xx < 0 || xx >= w as isize {
                            continue;
                        }
                        let q = yy as usize * w + xx as usize;
                        let wl = (-(luma(light[i]) - luma(light[q])).abs() / sigma).exp();
                        let wn = (-dist2(normal[i], normal[q]) * inv_n).exp();
                        let wa = (-dist2(albedo[i], albedo[q]) * inv_a).exp();
                        let wt = ky_w * kx_w * wl * wn * wa;
                        for c in 0..3 {
                            sum[c] += wt * light[q][c];
                        }
                        wsum += wt;
                        w2var += wt * wt * var[q];
                    }
                }
                // The centre tap weighs 1, so `wsum` is never zero.
                *o = (
                    [sum[0] / wsum, sum[1] / wsum, sum[2] / wsum],
                    w2var / (wsum * wsum),
                );
            }
        }
    });
    out.into_iter().unzip()
}

/// Denoises `input` with the à-trous filter. The sizes were checked by the caller.
///
/// With `prefilter`, the guides are cleaned first ([`ATrousParams::guides`]).
pub(crate) fn filter(input: &DenoiseInput, p: &ATrousParams, prefilter: bool) -> Vec<[f32; 4]> {
    let (w, h) = (input.size[0] as usize, input.size[1] as usize);
    // Not finite or negative samples (a firefly gone wrong) must not spread.
    let clean = |v: f32| if v.is_finite() { v.max(0.0) } else { 0.0 };
    // The guides the filter divides by and compares: cleaned when asked. The albedo that divides
    // must be the one that compares: a noisy one would make the lighting of each pixel (and so
    // its blend with a neighbour) wrong by a different factor.
    let (albedo, normal) = match p.guides.filter(|_| prefilter) {
        Some(g) => guides::clean(input.features, [w, h], &g),
        None => (input.features.albedo.clone(), input.features.normal.clone()),
    };
    let base = |i: usize| {
        albedo[i].map(|a| {
            if a.is_finite() {
                a.max(MIN_ALBEDO)
            } else {
                1.0
            }
        })
    };
    let mut light: Vec<[f32; 3]> = (0..w * h)
        .map(|i| {
            let (c, a) = (input.color[i], base(i));
            [clean(c[0]) / a[0], clean(c[1]) / a[1], clean(c[2]) / a[2]]
        })
        .collect();
    let mut var = match (&input.features.variance, p.sample_variance) {
        // The lighting is the radiance divided by the albedo: so is its noise (the variance
        // goes by the square).
        // With only a few samples each pixel's own estimate is itself noisy (and often zero when
        // the samples happen to agree), so it is smoothed once before the passes start.
        (Some(v), true) => {
            let demodulated: Vec<f32> = (0..w * h)
                .map(|i| {
                    let a = luma(base(i));
                    clean(v[i]) / (a * a)
                })
                .collect();
            box_mean(&demodulated, w, h, 1)
        }
        _ => local_variance(&light, w, h),
    };
    for k in 0..p.passes {
        (light, var) = pass(&light, &var, input, (&albedo, &normal), 1 << k, p);
    }
    (0..w * h)
        .map(|i| {
            let a = base(i);
            [
                light[i][0] * a[0],
                light[i][1] * a[1],
                light[i][2] * a[2],
                1.0,
            ]
        })
        .collect()
}
