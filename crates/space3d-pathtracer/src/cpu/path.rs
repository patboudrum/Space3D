//! One camera path on the CPU, as `radiance` in `shaders/pathtrace.wgsl`: surfaces with the
//! lamps sampled explicitly (one shadow ray each), everything else (sky, glowing triangles) found
//! by the bounces themselves. Positions are relative to the camera, which sits at the origin.

use std::f32::consts::PI;

use glam::Vec3;
use space3d_mesh::ImageData;

use super::base_map;
use super::surface::{Surface, frame, luma};
use super::trace::trace;
use crate::bvh::{Bvh, Tri};
use crate::material::PtMaterial;
use crate::normals;
use crate::upload::LightRecord;

/// Point and area lamps that are all shadow-tested at every point; with more, one is drawn.
const LAMPS_ALL: usize = 4;

/// The random numbers of the GPU tracer (PCG hash), so a seed means the same stream.
pub(super) struct Rng(u32);

fn pcg(v: u32) -> u32 {
    let s = v.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let w = ((s >> ((s >> 28) + 4)) ^ s).wrapping_mul(277_803_737);
    (w >> 22) ^ w
}

impl Rng {
    /// The stream of one pixel and sample (not of the tiling).
    pub(super) fn for_pixel(index: u32, sample: u32, seed: u32) -> Self {
        Self(pcg(
            pcg(index) ^ pcg(sample.wrapping_mul(0x9e37_79b9).wrapping_add(seed))
        ))
    }

    /// A number in `[0, 1)`.
    pub(super) fn next(&mut self) -> f32 {
        self.0 = pcg(self.0);
        (self.0 >> 8) as f32 * (1.0 / 16_777_216.0)
    }
}

/// Everything a path reads.
pub(super) struct World {
    pub bvh: Bvh,
    /// The palette: the default material, then the scene's.
    pub materials: Vec<PtMaterial>,
    /// The pictures materials may wear (`PtMaterial::base_map` indexes them).
    pub images: Vec<ImageData>,
    pub lights: Vec<LightRecord>,
    pub sky: Vec3,
    pub bounces: u32,
}

/// What one camera path returns: the radiance and the first hit's guides.
pub(super) struct Sample {
    pub color: Vec3,
    pub albedo: Vec3,
    pub normal: Vec3,
}

fn v3(a: [f32; 3]) -> Vec3 {
    Vec3::from(a)
}

fn corner_normal(t: &Tri, k: usize) -> Vec3 {
    normals::decode(t.normals[k]).as_vec3()
}

/// The shading point of a triangle hit.
struct Shading {
    /// Geometric normal, on the ray's side.
    ng: Vec3,
    /// Shading normal (smooth where the mesh asks for it), on the ray's side.
    n: Vec3,
    /// How far the shadow rays start above the facet (zero for flat triangles).
    lift: Vec3,
}

/// Barycentric weights of the corners 1 and 2 where the ray (`o`, `d`) crosses the triangle.
fn barycentric(t: &Tri, o: Vec3, d: Vec3) -> (f32, f32) {
    let (e1, e2) = (v3(t.e1), v3(t.e2));
    let pv = d.cross(e2);
    let s = (o - v3(t.v0)) / e1.dot(pv);
    (s.dot(pv), d.dot(s.cross(e1)))
}

fn shading(t: &Tri, o: Vec3, d: Vec3) -> Shading {
    let (e1, e2) = (v3(t.e1), v3(t.e2));
    let mut ng = e1.cross(e2).normalize();
    let b = barycentric(t, o, d);
    if ng.dot(d) > 0.0 {
        ng = -ng;
    }
    if t.normals == [0; 3] {
        return Shading {
            ng,
            n: ng,
            lift: Vec3::ZERO,
        };
    }
    let w = [1.0 - b.0 - b.1, b.0, b.1];
    let corners: [Vec3; 3] = std::array::from_fn(|k| corner_normal(t, k));
    let smooth = corners[0] * w[0] + corners[1] * w[1] + corners[2] * w[2];
    if smooth.length_squared() <= 1e-12 {
        return Shading {
            ng,
            n: ng,
            lift: Vec3::ZERO,
        };
    }
    // The corner normals follow the winding, not the ray: `side` turns them to face it.
    let side = if smooth.dot(ng) < 0.0 { -1.0 } else { 1.0 };
    // Raise the shadow rays' start onto the surface the corner normals stand for, so a coarse
    // mesh does not shadow itself past its own facets (ADR-0067).
    let p = v3(t.v0) + e1 * b.0 + e2 * b.1;
    let mut lift = Vec3::ZERO;
    for k in 0..3 {
        let corner = v3(t.v0) + [Vec3::ZERO, e1, e2][k];
        let n = corners[k].normalize() * side;
        lift -= w[k] * (p - corner).dot(n).min(0.0) * n;
    }
    Shading {
        ng,
        n: smooth.normalize() * side,
        lift,
    }
}

impl World {
    /// Is `reach` of the ray from `x` along `l` free?
    fn visible(&self, x: Vec3, n: Vec3, lift: Vec3, l: Vec3, reach: f32) -> bool {
        let eps = 2e-5 * (1.0 + x.length());
        trace(&self.bvh, x + lift + n * eps, l, reach, true).is_none()
    }

    /// The light of one lamp at `x` (one shadow ray), BRDF and cosine included.
    fn lamp(
        &self,
        light: &LightRecord,
        s: &Surface,
        x: Vec3,
        sh: &Shading,
        v: Vec3,
        rng: &mut Rng,
    ) -> Vec3 {
        let place = Vec3::new(light[0], light[1], light[2]);
        let radiance = Vec3::new(light[4], light[5], light[6]);
        let size = light[7];
        let (l, e, reach);
        if light[3] < 0.5 {
            // Sun: a cone of the given apparent diameter; its irradiance is PI * radiance.
            let cos_max = (size.to_radians() * 0.5).cos();
            let cz = 1.0 - rng.next() * (1.0 - cos_max);
            let sz = (1.0 - cz * cz).max(0.0).sqrt();
            let phi = 2.0 * PI * rng.next();
            l = frame(place.normalize()) * Vec3::new(sz * phi.cos(), sz * phi.sin(), cz);
            e = PI * radiance;
            reach = 1e30;
        } else if light[3] < 1.5 {
            // Point light: a ball whose surface radiance is radiance / r^2.
            let to = place - x;
            let dist = to.length();
            let r = size.max(0.01);
            if dist <= r {
                return Vec3::ZERO;
            }
            let cos_max = (1.0 - (r * r) / (dist * dist)).max(0.0).sqrt();
            let cz = 1.0 - rng.next() * (1.0 - cos_max);
            let sz = (1.0 - cz * cz).max(0.0).sqrt();
            let phi = 2.0 * PI * rng.next();
            l = frame(to / dist) * Vec3::new(sz * phi.cos(), sz * phi.sin(), cz);
            e = radiance / (r * r) * (2.0 * PI * (1.0 - cos_max));
            reach = (dist - r) * 0.999;
        } else {
            // Area light: a one-sided rectangle, a point chosen uniformly on it.
            let shine = Vec3::new(light[8], light[9], light[10]);
            let wx = Vec3::new(light[12], light[13], light[14]);
            let wy = (-shine).cross(wx);
            let at = place + wx * (rng.next() - 0.5) * size + wy * (rng.next() - 0.5) * light[11];
            let to = at - x;
            let dist = to.length();
            l = to / dist.max(1e-6);
            let cos_e = shine.dot(-l);
            if cos_e <= 0.0 {
                return Vec3::ZERO;
            }
            e = PI * radiance * cos_e / (dist * dist).max(1e-6);
            reach = dist * 0.999;
        }
        let cos = sh.n.dot(l);
        if cos <= 0.0 || !self.visible(x, sh.n, sh.lift, l, reach) {
            return Vec3::ZERO;
        }
        s.brdf(sh.n, v, l) * cos * e
    }

    /// Direct light at `x`: every sun and up to [`LAMPS_ALL`] lamps; with more, one lamp is
    /// drawn at random and its light weighted by their number.
    fn direct(&self, s: &Surface, x: Vec3, sh: &Shading, v: Vec3, rng: &mut Rng) -> Vec3 {
        let lamps = self.lights.iter().filter(|l| l[3] >= 0.5).count();
        let every = lamps <= LAMPS_ALL;
        let pick = (rng.next() * lamps as f32) as usize;
        let (mut total, mut seen) = (Vec3::ZERO, 0);
        for light in &self.lights {
            if light[3] >= 0.5 {
                seen += 1;
                if !every && seen - 1 != pick {
                    continue;
                }
                let weight = if every { 1.0 } else { lamps as f32 };
                total += self.lamp(light, s, x, sh, v, rng) * weight;
            } else {
                total += self.lamp(light, s, x, sh, v, rng);
            }
        }
        total
    }

    /// The radiance seen along the camera ray `d` (a unit vector) from the origin.
    pub(super) fn radiance(&self, d: Vec3, rng: &mut Rng) -> Sample {
        let (mut o, mut d) = (Vec3::ZERO, d);
        let mut through = Vec3::ONE;
        let mut sum = Vec3::ZERO;
        let mut first: Option<(Vec3, Vec3)> = None;
        for depth in 0..=self.bounces {
            let Some(hit) = trace(&self.bvh, o, d, f32::INFINITY, false) else {
                first.get_or_insert((self.sky.min(Vec3::ONE), Vec3::ZERO));
                sum += through * self.sky;
                break;
            };
            let x = o + d * hit.t;
            let tri = &self.bvh.tris[hit.tri as usize];
            let m = self
                .materials
                .get(tri.material as usize)
                .unwrap_or(&self.materials[0]);
            let worn;
            let m = match base_map::tinted(&self.images, m, tri, barycentric(tri, o, d)) {
                Some(t) => {
                    worn = t;
                    &worn
                }
                None => m,
            };
            let sh = shading(tri, o, d);
            let albedo = Vec3::from(m.base_color);
            first.get_or_insert((albedo.min(Vec3::ONE), sh.n));
            sum += through * Vec3::from(m.mean_emission());
            let v = -d;
            let s = Surface::new(m, sh.n.dot(v).max(1e-3));
            sum += through * self.direct(&s, x, &sh, v, rng);
            if depth == self.bounces {
                break;
            }
            let Some((dir, weight)) = s.bounce(sh.n, v, rng) else {
                break;
            };
            // Grooves or smoothing can bend the direction below the facet.
            if dir.dot(sh.ng) <= 0.0 {
                break;
            }
            through *= weight;
            // Dim paths end; from the fourth bounce on, Russian roulette thins out the others.
            let peak = through.max_element();
            if peak <= 1e-4 {
                break;
            }
            if depth >= 3 {
                let q = peak.clamp(0.05, 1.0);
                if rng.next() > q {
                    break;
                }
                through /= q;
            }
            o = x + sh.ng * (2e-5 * (1.0 + x.length()));
            d = dir;
        }
        let (albedo, normal) = first.unwrap_or_default();
        let finite = sum.is_finite() && luma(sum).is_finite();
        Sample {
            color: if finite { sum } else { Vec3::ZERO },
            albedo,
            normal,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;

    /// A facet of the unit sphere with the sphere's normals at its corners.
    fn facet(smooth: bool) -> Tri {
        let c = [
            DVec3::new(1.0, 0.0, 0.0),
            DVec3::new(0.0, 1.0, 0.0),
            DVec3::new(0.0, 0.0, 1.0),
        ];
        Tri {
            v0: c[0].as_vec3().to_array(),
            e1: (c[1] - c[0]).as_vec3().to_array(),
            e2: (c[2] - c[0]).as_vec3().to_array(),
            material: 0,
            uv: [[0.0; 2]; 3],
            normals: if smooth {
                c.map(normals::encode)
            } else {
                [0; 3]
            },
            id: 0,
        }
    }

    #[test]
    fn a_smooth_facet_bends_its_normal_and_lifts_its_shadow_rays() {
        let o = Vec3::splat(3.0);
        let d = Vec3::splat(-1.0).normalize();
        let flat = shading(&facet(false), o, d);
        assert_eq!(flat.lift, Vec3::ZERO);
        let smooth = shading(&facet(true), o, d);
        // The ray hits the centroid: the smooth normal is the (1, 1, 1) direction too, but the
        // point sits below the sphere the corners stand for, so it is raised along it.
        assert!(smooth.n.dot(flat.n) > 0.999);
        assert!(smooth.lift.dot(smooth.n) > 0.05, "{:?}", smooth.lift);
    }
}
