//! Clouds and atmosphere of a planet: the CPU reference of what `shaders/planet.wgsl` and
//! `shaders/atmosphere.wgsl` draw (keep them in step).

use crate::planet::{PlanetParams, shifted};
use crate::sky::{fbm, smoothstep};

/// Radius of the atmosphere shell, relative to the planet's, for an `atmosphere` setting in
/// `0..=1`. `1.0` (no shell) when the setting is 0.
pub fn atmosphere_shell(atmosphere: f32) -> f32 {
    if atmosphere > 0.0 {
        1.04 + 0.16 * atmosphere.min(1.0)
    } else {
        1.0
    }
}

/// Density of the clouds along the unit vector `dir` (from the planet's centre, in its own
/// space), in `0..=1`: 0 is clear sky, 1 is solid white. Gas giants have none (their bands are
/// already clouds).
pub fn cloud_density(planet: &PlanetParams, dir: [f32; 3]) -> f32 {
    if planet.clouds <= 0.0 || !planet.kind.has_ground() {
        return 0.0;
    }
    let q = shifted(dir, planet.seed_offset(), planet.scale * 1.4, 31.0);
    // Warp the coordinates by a slower noise so the clouds swirl instead of blobbing.
    let warp = (fbm(shifted(q, [0.0; 3], 0.7, 9.0)) - 0.5) * 3.0;
    let n = fbm([q[0] + warp, q[1] + warp, q[2] + warp]);
    let threshold = 0.64 - 0.30 * planet.clouds;
    smoothstep(threshold, threshold + 0.18, n)
}
