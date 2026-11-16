//! The surface model of `shaders/pathtrace.wgsl` on the CPU: a Lambert lobe, a GGX lobe with
//! visible-normal sampling and its Kulla-Conty multiple-scattering compensation. The clear coat
//! is left out (see [`super::CpuLimit`]). Same formulas, same tables, so both tracers agree.

use std::f32::consts::PI;

use glam::{Mat3, Vec3, Vec4};

use super::path::Rng;
use crate::material::PtMaterial;
use crate::multiscatter::{self, MU_N, ROUGH_MIN, ROUGH_N};

/// The reflectance of a point, as `Surface` in the shader (without the coat).
pub(super) struct Surface {
    f0: Vec3,
    /// Weight of the Lambert lobe, already dimmed by what the specular lobes return.
    diffuse: Vec3,
    spec_albedo: Vec3,
    /// Weight of the multiple-scattering lobe, `F_ms (1 - E(mu_o)) / (1 - E_avg)`.
    ms: Vec3,
    ms_albedo: Vec3,
    alpha: f32,
    roughness: f32,
}

pub(super) fn luma(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

/// An orthonormal frame whose third axis is `n` (Duff et al.).
pub(super) fn frame(n: Vec3) -> Mat3 {
    let s = if n.z >= 0.0 { 1.0 } else { -1.0 };
    let a = -1.0 / (s + n.z);
    let b = n.x * n.y * a;
    Mat3::from_cols(
        Vec3::new(1.0 + s * n.x * n.x * a, s * b, -s * n.x),
        Vec3::new(b, s + n.y * n.y * a, -n.y),
        n,
    )
}

fn d_ggx(ndh: f32, alpha: f32) -> f32 {
    let a2 = alpha * alpha;
    let d = ndh * ndh * (a2 - 1.0) + 1.0;
    a2 / (PI * d * d)
}

/// Height-correlated Smith visibility, already divided by `4 n.l n.v`.
fn v_smith(ndl: f32, ndv: f32, alpha: f32) -> f32 {
    let a2 = alpha * alpha;
    let gv = ndl * (ndv * ndv * (1.0 - a2) + a2).sqrt();
    let gl = ndv * (ndl * ndl * (1.0 - a2) + a2).sqrt();
    0.5 / (gv + gl).max(1e-4)
}

fn lambda_smith(x: f32, alpha: f32) -> f32 {
    let a2 = alpha * alpha;
    0.5 * ((1.0 + a2 * (1.0 - x * x) / (x * x).max(1e-6)).sqrt() - 1.0)
}

/// Split-sum environment BRDF, analytic fit (Karis).
fn env_brdf(ndv: f32, roughness: f32) -> (f32, f32) {
    let c0 = Vec4::new(-1.0, -0.0275, -0.572, 0.022);
    let c1 = Vec4::new(1.0, 0.0425, 1.04, -0.04);
    let r = roughness * c0 + c1;
    let a004 = (r.x * r.x).min((-9.28 * ndv).exp2()) * r.x + r.y;
    (-1.04 * a004 + r.z, 1.04 * a004 + r.w)
}

/// `E(mu)`: albedo of the lobe (Fresnel 1) at the cosine `mu`, bilinear in the table.
fn lobe_albedo(mu: f32, roughness: f32) -> f32 {
    let t = multiscatter::table();
    let r = ((roughness - ROUGH_MIN) / (1.0 - ROUGH_MIN)).clamp(0.0, 1.0) * (ROUGH_N - 1) as f32;
    let u = (mu * MU_N as f32 - 0.5).clamp(0.0, (MU_N - 1) as f32);
    let (r0, u0) = (r.floor() as usize, u.floor() as usize);
    let (r1, u1) = ((r0 + 1).min(ROUGH_N - 1), (u0 + 1).min(MU_N - 1));
    let (fr, fu) = (r - r.floor(), u - u.floor());
    let row = |r: usize| t[r * MU_N + u0] * (1.0 - fu) + t[r * MU_N + u1] * fu;
    row(r0) * (1.0 - fr) + row(r1) * fr
}

/// `E_avg`: the cosine-weighted mean of `E`.
fn lobe_albedo_mean(roughness: f32) -> f32 {
    let t = multiscatter::table();
    let r = ((roughness - ROUGH_MIN) / (1.0 - ROUGH_MIN)).clamp(0.0, 1.0) * (ROUGH_N - 1) as f32;
    let r0 = r.floor() as usize;
    let r1 = (r0 + 1).min(ROUGH_N - 1);
    let f = r - r.floor();
    t[ROUGH_N * MU_N + r0] * (1.0 - f) + t[ROUGH_N * MU_N + r1] * f
}

impl Surface {
    /// The surface of `m` seen at the cosine `ndv`.
    pub(super) fn new(m: &PtMaterial, ndv: f32) -> Self {
        let albedo = Vec3::from(m.base_color);
        let roughness = m.roughness.clamp(0.05, 1.0);
        let f0 = Vec3::splat(0.08 * m.specular).lerp(albedo, m.metallic);
        let (eb_x, eb_y) = env_brdf(ndv, roughness);
        let spec_albedo = (f0 * eb_x + Vec3::splat(eb_y)).clamp(Vec3::ZERO, Vec3::ONE);
        // Light that bounced several times between microfacets (Kulla-Conty).
        let e_o = lobe_albedo(ndv, roughness);
        let e_avg = lobe_albedo_mean(roughness);
        let f_avg = f0 + (Vec3::ONE - f0) / 21.0;
        let f_ms = f_avg * f_avg * e_avg / (Vec3::ONE - f_avg * (1.0 - e_avg));
        let ms_albedo = f_ms * (1.0 - e_o);
        let ms = ms_albedo / (1.0 - e_avg).max(1e-3);
        let diffuse =
            albedo * (1.0 - m.metallic) * (Vec3::ONE - spec_albedo - ms_albedo).max(Vec3::ZERO);
        Self {
            f0,
            diffuse,
            spec_albedo,
            ms,
            ms_albedo,
            alpha: roughness * roughness,
            roughness,
        }
    }

    /// The BRDF (without the cosine) for the light direction `l`.
    pub(super) fn brdf(&self, n: Vec3, v: Vec3, l: Vec3) -> Vec3 {
        let ndl = n.dot(l).max(0.0);
        let ndv = n.dot(v).max(1e-3);
        let h = (l + v).normalize();
        let ndh = n.dot(h).max(0.0);
        let vdh = v.dot(h).max(0.0);
        let multiple = self.ms * (1.0 - lobe_albedo(ndl, self.roughness));
        let fresnel = self.f0 + (Vec3::ONE - self.f0) * (1.0 - vdh).powi(5);
        (self.diffuse + multiple) / PI
            + fresnel * (d_ggx(ndh, self.alpha) * v_smith(ndl, ndv, self.alpha))
    }

    /// Chance that a path leaves through the GGX lobe (otherwise the diffuse one).
    fn p_spec(&self) -> f32 {
        let (ls, ld) = (luma(self.spec_albedo), luma(self.diffuse));
        let total = ls + ld + luma(self.ms_albedo);
        if total <= 1e-6 {
            return 0.0;
        }
        let p = ls / total;
        if ls > 0.0 && ld > 0.0 {
            p.clamp(0.1, 0.9)
        } else {
            p
        }
    }

    /// Samples a direction: `(direction, BRDF * cosine / pdf)`; `None` = the path is absorbed.
    pub(super) fn bounce(&self, n: Vec3, v: Vec3, rng: &mut Rng) -> Option<(Vec3, Vec3)> {
        if luma(self.spec_albedo) + luma(self.diffuse) + luma(self.ms_albedo) <= 1e-6 {
            return None;
        }
        let p_spec = self.p_spec();
        let tbn = frame(n);
        if rng.next() >= p_spec {
            // Cosine-weighted hemisphere: the weight is the diffuse one plus the multiple-
            // scattering lobe, which depends on the direction chosen.
            let r = rng.next().sqrt();
            let phi = 2.0 * PI * rng.next();
            let local = Vec3::new(r * phi.cos(), r * phi.sin(), (1.0 - r * r).max(0.0).sqrt());
            let multiple = self.ms * (1.0 - lobe_albedo(local.z, self.roughness));
            return Some((tbn * local, (self.diffuse + multiple) / (1.0 - p_spec)));
        }
        // Visible-normal sampling of GGX (Heitz 2018).
        let alpha = self.alpha;
        let vl = tbn.transpose() * v;
        let vh = Vec3::new(alpha * vl.x, alpha * vl.y, vl.z).normalize();
        let lensq = vh.x * vh.x + vh.y * vh.y;
        let t1 = if lensq > 0.0 {
            Vec3::new(-vh.y, vh.x, 0.0) / lensq.sqrt()
        } else {
            Vec3::X
        };
        let t2 = vh.cross(t1);
        let r = rng.next().sqrt();
        let phi = 2.0 * PI * rng.next();
        let a = r * phi.cos();
        let k = 0.5 * (1.0 + vh.z);
        let b = (1.0 - k) * (1.0 - a * a).max(0.0).sqrt() + k * r * phi.sin();
        let nh = a * t1 + b * t2 + (1.0 - a * a - b * b).max(0.0).sqrt() * vh;
        let hl = Vec3::new(alpha * nh.x, alpha * nh.y, nh.z.max(0.0)).normalize();
        let h = tbn * hl;
        let l = 2.0 * v.dot(h) * h - v;
        let (ndl, ndv) = (n.dot(l), n.dot(v).max(1e-3));
        if ndl <= 0.0 {
            return None;
        }
        let vdh = v.dot(h).max(0.0);
        let (lv, ll) = (lambda_smith(ndv, alpha), lambda_smith(ndl, alpha));
        let g = (1.0 + lv) / (1.0 + lv + ll); // G2 / G1
        let fresnel = self.f0 + (Vec3::ONE - self.f0) * (1.0 - vdh).powi(5);
        Some((l, fresnel * (g / p_spec)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A white furnace: a rough dielectric under uniform light returns what it gets, nearly
    /// (energy is conserved by the lobes: the mean of `weight` over the bounces is ≤ 1).
    #[test]
    fn the_bounce_weights_never_gain_energy() {
        let mut m = PtMaterial::DEFAULT;
        m.base_color = [1.0; 3];
        m.roughness = 0.5;
        let s = Surface::new(&m, 0.7);
        let n = Vec3::Z;
        let v = Vec3::new(0.714, 0.0, 0.7).normalize();
        let mut rng = Rng::for_pixel(7, 0, 0);
        let (mut sum, count) = (Vec3::ZERO, 20_000);
        for _ in 0..count {
            if let Some((_, w)) = s.bounce(n, v, &mut rng) {
                sum += w;
            }
        }
        let mean = sum / count as f32;
        assert!(mean.x > 0.8 && mean.x < 1.02, "albedo {mean}");
    }

    #[test]
    fn the_frame_is_orthonormal() {
        for n in [Vec3::Z, -Vec3::Z, Vec3::new(1.0, 2.0, -3.0).normalize()] {
            let f = frame(n);
            assert!((f.x_axis.dot(f.y_axis)).abs() < 1e-5);
            assert!((f.x_axis.dot(n)).abs() < 1e-5);
            assert!((f.x_axis.length() - 1.0).abs() < 1e-5);
        }
    }
}
