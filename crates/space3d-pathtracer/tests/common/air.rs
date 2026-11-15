//! CPU model of the light that reaches a point of a planet's air (`sun_reach` in
//! `shaders/pathtrace_atmo.wgsl`), shared by the tests that mirror the halo march.

use glam::DVec3;

/// The share, per colour, of a light along the unit direction `to_light` that reaches `pos` (in
/// the planet's unit space; shell radius `shell`, Mie share `mie_share`): zero in the planet's
/// shadow (edge blurred over 0.02 for a point light), else what the air up to the shell's exit lets through,
/// by a plain 400-step march (the shader takes eight with a quadratic spacing).
pub fn sun_reach(
    pos: DVec3,
    to_light: DVec3,
    shell: f64,
    colour: [f32; 3],
    mie_share: f64,
) -> [f64; 3] {
    let along = pos.dot(to_light);
    let rho2 = (pos.length_squared() - along * along).max(0.0);
    let mut seen = 1.0;
    if along < 0.0 {
        let width = 0.02;
        let t = ((rho2.sqrt() - (1.0 - width)) / (2.0 * width)).clamp(0.0, 1.0);
        seen = t * t * (3.0 - 2.0 * t);
        if seen <= 0.0 {
            return [0.0; 3];
        }
    }
    let reach = -along + (shell * shell - rho2).max(0.0).sqrt();
    let mean = colour.iter().map(|&c| f64::from(c)).sum::<f64>() / 3.0;
    let steps = 400;
    let ds = reach / f64::from(steps);
    let mut optical = [0.0; 3];
    for i in 0..steps {
        let at = pos + to_light * ((f64::from(i) + 0.5) * ds);
        let alt = ((at.length() - 1.0) / (shell - 1.0)).clamp(0.0, 1.0);
        let air = (1.0 - alt) * ds * 2.5 / (shell - 1.0);
        for k in 0..3 {
            optical[k] += f64::from(colour[k]) / mean * (-alt * 5.0).exp() * air
                + (-alt * 15.0).exp() * air * mie_share;
        }
    }
    optical.map(|o| seen * (-o).exp())
}
