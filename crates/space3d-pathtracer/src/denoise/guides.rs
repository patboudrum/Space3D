//! Cleaning the albedo and normal guides before the à-trous filter compares them.
//!
//! The guides are averages of a handful of samples: flat where a surface is, but noisy on
//! silhouettes, reflections, fog and with depth of field. The filter judges every tap by the
//! guides' difference, so noise in them makes it refuse neighbours it should have blended (or
//! blend across a real edge). One edge-preserving pass averages the noise away first: a tap
//! counts less as the pair (albedo, normal) differs more, so a real edge, much larger than the
//! noise, stays sharp.

use super::atrous::par_rows;
use crate::Features;

/// Spatial weights of the 5 x 5 window (B3 spline, as the à-trous kernel).
const KERNEL: [f32; 5] = [1.0 / 16.0, 1.0 / 4.0, 3.0 / 8.0, 1.0 / 4.0, 1.0 / 16.0];

/// Settings of the guide cleaning.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GuideParams {
    /// Albedo difference (length of the vector difference) at which a tap's weight is 1/e.
    pub sigma_albedo: f32,
    /// Same for the normal.
    pub sigma_normal: f32,
    /// Number of passes; the taps of pass `k` are `2^k` pixels apart (2 passes reach ±6).
    pub passes: u32,
}

impl Default for GuideParams {
    fn default() -> Self {
        Self {
            sigma_albedo: 0.45,
            sigma_normal: 0.7,
            passes: 2,
        }
    }
}

fn dist2(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]) * (a[i] - b[i])).sum()
}

type Guide = Vec<[f32; 3]>;

/// One pass over both guides, taps `step` pixels apart.
fn pass(
    albedo: &Guide,
    normal: &Guide,
    size: [usize; 2],
    step: usize,
    p: &GuideParams,
) -> (Guide, Guide) {
    let [w, h] = size;
    let (inv_a, inv_n) = (
        1.0 / (p.sigma_albedo * p.sigma_albedo),
        1.0 / (p.sigma_normal * p.sigma_normal),
    );
    let mut out = vec![([0.0f32; 3], [0.0f32; 3]); w * h];
    par_rows(&mut out, w, |y0, rows| {
        for (j, row) in rows.chunks_mut(w).enumerate() {
            let y = y0 + j;
            for (x, o) in row.iter_mut().enumerate() {
                let i = y * w + x;
                let (mut sa, mut sn, mut wsum) = ([0.0f32; 3], [0.0f32; 3], 0.0f32);
                for (ky, ky_w) in KERNEL.iter().enumerate() {
                    let Some(yy) = (y + ky * step).checked_sub(2 * step).filter(|&v| v < h) else {
                        continue;
                    };
                    for (kx, kx_w) in KERNEL.iter().enumerate() {
                        let Some(xx) = (x + kx * step).checked_sub(2 * step).filter(|&v| v < w)
                        else {
                            continue;
                        };
                        let q = yy * w + xx;
                        let d = dist2(albedo[i], albedo[q]) * inv_a
                            + dist2(normal[i], normal[q]) * inv_n;
                        let wt = ky_w * kx_w * (-d).exp();
                        for c in 0..3 {
                            sa[c] += wt * albedo[q][c];
                            sn[c] += wt * normal[q][c];
                        }
                        wsum += wt;
                    }
                }
                // The centre tap weighs more than 0: `wsum` is never zero.
                *o = (sa.map(|v| v / wsum), sn.map(|v| v / wsum));
            }
        }
    });
    out.into_iter().unzip()
}

/// The albedo and normal of `features` cleaned, in that order; `size` is `[width, height]`.
/// Not finite values count as zero (they must not spread).
pub(crate) fn clean(features: &Features, size: [usize; 2], p: &GuideParams) -> (Guide, Guide) {
    let fix = |v: &[f32; 3]| v.map(|c| if c.is_finite() { c } else { 0.0 });
    let mut albedo: Guide = features.albedo.iter().map(fix).collect();
    let mut normal: Guide = features.normal.iter().map(fix).collect();
    for k in 0..p.passes {
        (albedo, normal) = pass(&albedo, &normal, size, 1 << k, p);
    }
    (albedo, normal)
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 64;
    const H: usize = 32;

    fn noise(i: u32) -> f32 {
        let w = i.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
        let w = ((w >> ((w >> 28) + 4)) ^ w).wrapping_mul(277_803_737);
        ((w >> 8) as f32 / 8_388_608.0) - 1.0
    }

    /// A step between two flat surfaces, both guides noisy.
    fn step(amp: f32) -> Features {
        let mut f = Features {
            albedo: vec![],
            normal: vec![],
            variance: None,
        };
        for i in 0..(W * H) as u32 {
            let right = i as usize % W >= W / 2;
            let (a, n) = if right {
                (0.8, [1.0, 0.0, 0.0])
            } else {
                (0.2, [0.0, 1.0, 0.0])
            };
            f.albedo.push([a + noise(3 * i) * amp; 3]);
            f.normal
                .push([0, 1, 2].map(|c| n[c] + noise(7 * i + c as u32 + 1) * amp));
        }
        f
    }

    #[test]
    fn noise_is_averaged_and_the_step_stays() {
        let f = step(0.2);
        let (albedo, _) = clean(&f, [W, H], &GuideParams::default());
        // RMS distance to the true value, away from the step and one pixel from it.
        let err = |g: &[[f32; 3]], xs: std::ops::Range<usize>, truth: f32| {
            let (mut s, mut n) = (0.0f32, 0.0f32);
            for y in 4..H - 4 {
                for x in xs.clone() {
                    s += (g[y * W + x][0] - truth).powi(2);
                    n += 1.0;
                }
            }
            (s / n).sqrt()
        };
        let (before, after) = (
            err(&f.albedo, 8..W / 2 - 8, 0.2),
            err(&albedo, 8..W / 2 - 8, 0.2),
        );
        assert!(after < before * 0.5, "{after} vs {before}");
        // The columns next to the step keep their side's value: no mixing of 0.2 and 0.8.
        let near = err(&albedo, W / 2 - 2..W / 2, 0.2).max(err(&albedo, W / 2..W / 2 + 2, 0.8));
        assert!(near < 0.15, "the step is smeared: {near}");
    }

    #[test]
    fn without_edge_stopping_the_step_would_blur() {
        let f = step(0.0);
        let blur = GuideParams {
            sigma_albedo: 100.0,
            sigma_normal: 100.0,
            ..GuideParams::default()
        };
        let (soft, _) = clean(&f, [W, H], &blur);
        let (sharp, _) = clean(&f, [W, H], &GuideParams::default());
        let at = (H / 2) * W + W / 2 - 1;
        assert!((soft[at][0] - 0.2).abs() > 0.1, "{}", soft[at][0]);
        assert!((sharp[at][0] - 0.2).abs() < 0.02, "{}", sharp[at][0]);
    }

    #[test]
    fn not_finite_values_count_as_zero() {
        let mut f = step(0.0);
        f.albedo[100] = [f32::NAN; 3];
        let (a, n) = clean(&f, [W, H], &GuideParams::default());
        assert!(a.iter().chain(&n).all(|v| v.iter().all(|c| c.is_finite())));
    }
}
