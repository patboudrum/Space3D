//! The surface of a moon: craters of two sizes over dark plains. `shaders/planet.wgsl` mirrors
//! it (keep them in step).
//!
//! Craters sit on a jittered 3D grid of the direction from the centre: each pixel looks at the
//! eight cells around it, so a crater is never cut at a cell border (its radius stays under half
//! a cell).

use crate::planet::{PlanetParams, PlanetSurface, mix3, shifted};
use crate::sky::{fbm, hash3, smoothstep};

/// Two uniform numbers in `[0, 1]` (16 bits each) from one hash.
fn halves(h: u32) -> [f32; 2] {
    [(h & 0xFFFF) as f32 / 65535.0, (h >> 16) as f32 / 65535.0]
}

/// Height (negative in a bowl) and rim brightness of the craters around `q`, in grid cells.
fn craters(q: [f32; 3]) -> (f32, f32) {
    let base = q.map(|c| (c - 0.5).floor() as i32);
    let (mut height, mut rim) = (0.0, 0.0);
    for corner in 0..8 {
        let cell = [0, 1, 2].map(|i| base[i] + ((corner >> i) & 1));
        let [x, y] = halves(hash3(cell[0], cell[1], cell[2]));
        let [z, w] = halves(hash3(cell[0] + 101, cell[1] + 211, cell[2] + 307));
        let centre = [x, y, z].map(|c| 0.2 + 0.6 * c);
        let radius = 0.1 + 0.32 * w * w;
        let d2: f32 = (0..3)
            .map(|i| (q[i] - (cell[i] as f32 + centre[i])).powi(2))
            .sum();
        let d = d2.sqrt() / radius;
        if d < 1.0 {
            height -= 0.9 * (1.0 - d * d);
        }
        let ring = (d - 1.0) / 0.25;
        let bump = (-ring * ring).exp();
        height += 0.35 * bump;
        rim += bump;
    }
    (height, rim.min(1.0))
}

/// The look of the moon along the unit vector `dir`.
pub(crate) fn moon_surface(planet: &PlanetParams, dir: [f32; 3]) -> PlanetSurface {
    let offset = planet.seed_offset();
    let [highland, plain, ejecta] = planet.palette;
    let (big_h, big_rim) = craters(shifted(dir, offset, planet.scale * 3.0, 0.0));
    let (small_h, small_rim) = craters(shifted(dir, offset, planet.scale * 9.0, 23.0));
    let threshold = 0.72 - 0.4 * planet.coverage;
    let maria = smoothstep(
        threshold,
        threshold + 0.08,
        fbm(shifted(dir, offset, planet.scale * 0.6, 5.0)),
    );
    let bumps = big_h + 0.4 * small_h;
    let tone = (1.0 + 0.5 * bumps).clamp(0.6, 1.15);
    let rim = (big_rim + 0.5 * small_rim).min(1.0);
    let ground = mix3(highland, plain, maria);
    let albedo = mix3(ground, ejecta, rim * 0.5).map(|c| (c * tone).min(1.0));
    PlanetSurface {
        albedo,
        roughness: 0.9,
        height: (0.55 + 0.45 * bumps - 0.05 * maria).clamp(0.0, 1.0),
        city: 0.0,
    }
}
