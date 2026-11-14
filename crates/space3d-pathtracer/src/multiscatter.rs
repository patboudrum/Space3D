//! Directional albedo of the GGX lobe, for its multiple-scattering compensation.
//!
//! A single-scattering microfacet lobe loses the light that bounces between microfacets before
//! leaving: a rough metal comes out darker than it should. Kulla & Conty (2017) add back a
//! diffuse-like lobe `f_ms = F_ms (1 - E(mu_o)) (1 - E(mu_i)) / (pi (1 - E_avg))`, where `E(mu)`
//! is the albedo of the lobe (with a Fresnel term of 1) seen at the cosine `mu` and `E_avg` its
//! cosine-weighted mean. The shader needs both for every roughness, so they are tabulated here
//! once, with the very estimator the shader samples the lobe with (visible normals): the
//! compensation then matches the lobe exactly instead of a curve fit.

use std::f32::consts::TAU;
use std::sync::OnceLock;

use glam::Vec3;

/// Cosines in the table (cell centres: `(i + 0.5) / MU_N`).
pub(crate) const MU_N: usize = 32;
/// Roughnesses in the table, from [`ROUGH_MIN`] to 1 (the renderer clamps below that).
pub(crate) const ROUGH_N: usize = 32;
/// Smoothest roughness the tracer uses.
pub(crate) const ROUGH_MIN: f32 = 0.05;
/// Floats uploaded: `E` for every (roughness, cosine), then `E_avg` for every roughness. A
/// multiple of 4 (the shader reads a uniform array of `vec4`).
pub(crate) const LEN: usize = ROUGH_N * MU_N + ROUGH_N;

/// Samples per entry.
const SAMPLES: u32 = 4096;

fn lambda(x: f32, alpha: f32) -> f32 {
    let a2 = alpha * alpha;
    0.5 * ((1.0 + a2 * (1.0 - x * x) / (x * x).max(1e-6)).sqrt() - 1.0)
}

/// Van der Corput sequence in base 2.
fn radical_inverse(mut bits: u32) -> f32 {
    bits = bits.rotate_right(16);
    bits = ((bits & 0x5555_5555) << 1) | ((bits & 0xAAAA_AAAA) >> 1);
    bits = ((bits & 0x3333_3333) << 2) | ((bits & 0xCCCC_CCCC) >> 2);
    bits = ((bits & 0x0F0F_0F0F) << 4) | ((bits & 0xF0F0_F0F0) >> 4);
    bits = ((bits & 0x00FF_00FF) << 8) | ((bits & 0xFF00_FF00) >> 8);
    bits as f32 * 2.328_306_4e-10
}

/// Albedo of the GGX lobe (Fresnel 1, height-correlated Smith) at the cosine `mu`, by
/// visible-normal sampling: the mean of `G2 / G1` over the reflected directions above the
/// surface. The same estimator as `bounce` in `pathtrace.wgsl`.
pub(crate) fn albedo(mu: f32, alpha: f32) -> f32 {
    let mu = mu.clamp(1e-3, 1.0);
    let v = Vec3::new((1.0 - mu * mu).sqrt(), 0.0, mu);
    let vh = Vec3::new(alpha * v.x, alpha * v.y, v.z).normalize();
    let lensq = vh.x * vh.x + vh.y * vh.y;
    let t1 = if lensq > 0.0 {
        Vec3::new(-vh.y, vh.x, 0.0) / lensq.sqrt()
    } else {
        Vec3::X
    };
    let t2 = vh.cross(t1);
    let k = 0.5 * (1.0 + vh.z);
    let lambda_v = lambda(mu, alpha);
    let mut sum = 0.0;
    for i in 0..SAMPLES {
        let r = ((i as f32 + 0.5) / SAMPLES as f32).sqrt();
        let phi = TAU * radical_inverse(i);
        let a = r * phi.cos();
        let b = (1.0 - k) * (1.0 - a * a).max(0.0).sqrt() + k * r * phi.sin();
        let nh = a * t1 + b * t2 + (1.0 - a * a - b * b).max(0.0).sqrt() * vh;
        let h = Vec3::new(alpha * nh.x, alpha * nh.y, nh.z.max(0.0)).normalize();
        let l = 2.0 * v.dot(h) * h - v;
        if l.z > 0.0 {
            sum += (1.0 + lambda_v) / (1.0 + lambda_v + lambda(l.z, alpha));
        }
    }
    (sum / SAMPLES as f32).clamp(0.0, 1.0)
}

/// Roughness of row `i`.
pub(crate) fn roughness_at(i: usize) -> f32 {
    ROUGH_MIN + (1.0 - ROUGH_MIN) * i as f32 / (ROUGH_N - 1) as f32
}

/// Cosine of column `j`.
pub(crate) fn mu_at(j: usize) -> f32 {
    (j as f32 + 0.5) / MU_N as f32
}

/// The table: `E[roughness row][cosine column]` (row-major), then `E_avg` per roughness row.
/// Built on first use (a few tens of milliseconds), shared afterwards.
pub(crate) fn table() -> &'static [f32; LEN] {
    static TABLE: OnceLock<[f32; LEN]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut out = [0.0; LEN];
        for i in 0..ROUGH_N {
            let rough = roughness_at(i);
            let alpha = rough * rough;
            let mut mean = 0.0;
            for j in 0..MU_N {
                let e = albedo(mu_at(j), alpha);
                out[i * MU_N + j] = e;
                // E_avg = 2 * integral of E(mu) mu dmu.
                mean += 2.0 * e * mu_at(j) / MU_N as f32;
            }
            out[ROUGH_N * MU_N + i] = mean.min(1.0);
        }
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    /// The lobe's albedo by brute force over the hemisphere with the explicit formula the
    /// shader's `brdf` uses (`D * V * cos`), independent of the sampling.
    fn brute_force(mu: f32, alpha: f32) -> f32 {
        let a2 = alpha * alpha;
        let (nt, np) = (1500, 720);
        let mut sum = 0.0f64;
        for it in 0..nt {
            // Uniform in the angle: fine for alpha >= 0.1.
            let theta = (it as f32 + 0.5) / nt as f32 * (PI / 2.0);
            let (st, ct) = theta.sin_cos();
            for ip in 0..np {
                let phi = (ip as f32 + 0.5) / np as f32 * TAU;
                let l = Vec3::new(st * phi.cos(), st * phi.sin(), ct);
                let v = Vec3::new((1.0 - mu * mu).sqrt(), 0.0, mu);
                let h = (l + v).normalize();
                let d = h.z * h.z * (a2 - 1.0) + 1.0;
                let d = a2 / (PI * d * d);
                let gv = l.z * (mu * mu * (1.0 - a2) + a2).sqrt();
                let gl = mu * (l.z * l.z * (1.0 - a2) + a2).sqrt();
                let vis = 0.5 / (gv + gl).max(1e-4);
                sum += f64::from(d * vis * l.z * st);
            }
        }
        (sum * f64::from(PI / 2.0 / nt as f32) * f64::from(TAU / np as f32)) as f32
    }

    #[test]
    fn the_sampled_albedo_matches_the_explicit_brdf() {
        for (mu, rough) in [
            (1.0, 0.7),
            (0.6, 0.7),
            (0.3, 0.7),
            (0.8, 1.0),
            (0.5, 0.5),
            (0.05, 0.7),
            (0.1, 1.0),
        ] {
            let alpha: f32 = rough * rough;
            let exact = brute_force(mu, alpha);
            let sampled = albedo(mu, alpha);
            assert!(
                (exact - sampled).abs() < 0.01,
                "mu {mu} rough {rough}: {exact} vs {sampled}"
            );
        }
    }

    #[test]
    fn the_albedo_is_a_smooth_fraction_that_shrinks_with_roughness() {
        let t = table();
        assert!(t.iter().all(|e| (0.0..=1.0).contains(e)));
        // Normal incidence: smoother = brighter; the smoothest lobe keeps almost everything.
        let column = MU_N - 1;
        for i in 1..ROUGH_N {
            assert!(t[i * MU_N + column] <= t[(i - 1) * MU_N + column] + 2e-3);
        }
        assert!(t[column] > 0.99);
        // The roughest lobe loses a lot (a known 0.3 to 0.6 range for GGX at alpha 1).
        let rough = t[(ROUGH_N - 1) * MU_N + column];
        assert!((0.3..0.7).contains(&rough), "{rough}");
        // The mean is the cosine-weighted integral of the column values.
        for i in 0..ROUGH_N {
            let mean = t[ROUGH_N * MU_N + i];
            let again: f32 = (0..MU_N)
                .map(|j| 2.0 * t[i * MU_N + j] * mu_at(j) / MU_N as f32)
                .sum();
            assert!((mean - again).abs() < 1e-5);
            assert!(mean <= 1.0 && mean > 0.0, "row {i}: {mean}");
        }
    }

    #[test]
    fn the_table_is_ready_for_a_vec4_uniform() {
        assert_eq!(LEN % 4, 0);
        assert_eq!(roughness_at(0), ROUGH_MIN);
        assert!((roughness_at(ROUGH_N - 1) - 1.0).abs() < 1e-6);
    }
}
