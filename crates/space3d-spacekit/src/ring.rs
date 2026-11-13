//! Rings of a planet and the shadows they cast: the CPU reference of what `shaders/planet.wgsl`
//! and `shaders/ring.wgsl` draw (keep them in step).
//!
//! The ring is a flat disc in the planet's equatorial plane (`y = 0` in planet space) between
//! `ring_inner` and `ring_outer` planet radii. Distances below are in planet radii and
//! directions are unit vectors in planet space.

use crate::planet::PlanetParams;
use crate::sky::{mix, smoothstep, value_noise};

/// Fine banding and broad density waves of the ring at the relative position `t` in `0..=1`.
fn bands(planet: &PlanetParams, t: f32) -> (f32, f32) {
    let off = planet.seed_offset();
    let fine = value_noise([t * 16.0 + off[0], off[1], off[2]]);
    let coarse = value_noise([t * 5.0 + off[0] + 11.0, off[1] + 3.0, off[2] + 5.0]);
    (fine, coarse)
}

/// Opacity of the ring at distance `r` from the planet's centre, in `0..=1`: 0 off the ring and
/// in its gap, rising to the `ring` setting in the dense bands. Edges fade out.
pub fn ring_density(planet: &PlanetParams, r: f32) -> f32 {
    let span = planet.ring_outer - planet.ring_inner;
    let t = (r - planet.ring_inner) / span;
    if planet.ring <= 0.0 || !(0.0..=1.0).contains(&t) {
        return 0.0;
    }
    let (fine, coarse) = bands(planet, t);
    let edge = smoothstep(0.0, 0.04, t) * (1.0 - smoothstep(0.94, 1.0, t));
    let body = smoothstep(0.15, 0.85, 0.6 * coarse + 0.4 * fine);
    // A Cassini-like division at a seed-dependent place.
    let gap_at = 0.4 + 0.35 * planet.seed_offset()[0] / 64.0;
    let gap = 1.0 - smoothstep(0.012, 0.03, (t - gap_at).abs());
    (edge * (0.3 + 0.7 * body) * (1.0 - 0.95 * gap) * planet.ring * 1.25).clamp(0.0, 1.0)
}

/// Linear RGB colour of the ring at distance `r` (the colour setting, varied along the bands).
pub fn ring_color_at(planet: &PlanetParams, r: f32) -> [f32; 3] {
    let t = ((r - planet.ring_inner) / (planet.ring_outer - planet.ring_inner)).clamp(0.0, 1.0);
    let tone = mix(0.8, 1.2, bands(planet, t).0);
    planet.ring_color.map(|c| (c * tone).min(1.0))
}

/// Light reaching the point `p` of the ring (planet space) from the direction `to_light`: 0 in
/// the shadow of the planet, 1 in the sun, a short blur between.
pub fn planet_shadow_on_ring(p: [f32; 3], to_light: [f32; 3]) -> f32 {
    let along = p[0] * to_light[0] + p[1] * to_light[1] + p[2] * to_light[2];
    let dist2 = p.iter().map(|c| c * c).sum::<f32>() - along * along;
    // Only a light beyond the point (towards the planet) can be blocked by it.
    if along >= 0.0 {
        return 1.0;
    }
    smoothstep(0.94, 1.04, dist2.max(0.0).sqrt())
}

/// How much of the light the ring blocks at the planet's surface point `dir`, in `0..=1`: the
/// ring's opacity where the ray towards the light crosses its plane, only on the lit side.
pub fn ring_shadow_on_planet(planet: &PlanetParams, dir: [f32; 3], to_light: [f32; 3]) -> f32 {
    if planet.ring <= 0.0 || to_light[1].abs() < 1e-4 {
        return 0.0;
    }
    let t = -dir[1] / to_light[1];
    if t <= 0.0 {
        return 0.0;
    }
    let hit = [dir[0] + to_light[0] * t, dir[2] + to_light[2] * t];
    let r = (hit[0] * hit[0] + hit[1] * hit[1]).sqrt();
    let lit = smoothstep(
        0.0,
        0.2,
        dir[0] * to_light[0] + dir[1] * to_light[1] + dir[2] * to_light[2],
    );
    ring_density(planet, r) * lit
}
