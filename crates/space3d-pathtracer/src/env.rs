//! The world as a light: parameters for the shader's nebula and a sampling table.
//!
//! The shader evaluates the nebula itself (a port of `space3d_spacekit::nebula_color`); this
//! table only tells it where to aim shadow rays. The sphere is cut into equal-area cells
//! (`u` = azimuth, `v` = height, `y = 1 - 2v`) and a cell's weight is the luminance of the
//! radiance at its centre. A cell is chosen from a marginal then a conditional cumulative
//! distribution, so the density of directions is `cell weight * cells / 4 pi`.

use std::f32::consts::TAU;

use space3d_spacekit::nebula_color;

use crate::scene::PtScene;

/// Cells around the sky (azimuth).
pub(crate) const ENV_W: u32 = 128;
/// Cells from pole to pole.
pub(crate) const ENV_H: u32 = 64;

/// The world the tracer lights the scene with: valid and actually emitting.
fn lit_world(scene: &PtScene) -> Option<&space3d_spacekit::WorldParams> {
    scene
        .world
        .as_ref()
        .filter(|w| w.validate().is_ok() && w.nebula_amount > 0.0 && w.light_intensity > 0.0)
}

/// Five `vec4` for the shader: seed offset + light gain, nebula (amount, scale, glow), palette
/// (the spare lanes of its first two colours carry the star density and brightness). Amount 0
/// switches the nebula off, density or brightness 0 the stars.
pub(crate) fn params(scene: &PtScene) -> [f32; 20] {
    let Some(w) = scene.world.as_ref().filter(|w| w.validate().is_ok()) else {
        return [0.0; 20];
    };
    let [ox, oy, oz] = w.seed_offset();
    let [a, b, c] = w.palette;
    let mut out = [0.0; 20];
    let rows = [
        [ox, oy, oz, w.light_intensity],
        [w.nebula_amount, w.nebula_scale, w.nebula_glow, 0.0],
        [a[0], a[1], a[2], w.star_density],
        [b[0], b[1], b[2], w.star_brightness],
        [c[0], c[1], c[2], 0.0],
    ];
    for (i, row) in rows.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(row);
    }
    out
}

/// Unit direction through the centre of cell (`i`, `j`).
fn cell_dir(i: u32, j: u32) -> [f32; 3] {
    let phi = TAU * (i as f32 + 0.5) / ENV_W as f32;
    let y = 1.0 - 2.0 * (j as f32 + 0.5) / ENV_H as f32;
    let s = (1.0 - y * y).max(0.0).sqrt();
    [s * phi.cos(), y, s * phi.sin()]
}

/// The cumulative distributions (`ENV_H` marginal values, then `ENV_W` per row), or `None` when
/// the world sheds no light (the shader then relies on the surfaces' own sampling alone).
pub(crate) fn table(scene: &PtScene) -> Option<Vec<f32>> {
    let world = lit_world(scene)?;
    let gain = world.light_intensity;
    let sky = scene.sky;
    let mut weights = Vec::with_capacity((ENV_W * ENV_H) as usize);
    for j in 0..ENV_H {
        for i in 0..ENV_W {
            let n = nebula_color(world, cell_dir(i, j));
            let c = [0, 1, 2].map(|k| sky[k] + gain * n[k]);
            weights.push((0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]).max(0.0));
        }
    }
    let mean = weights.iter().sum::<f32>() / weights.len() as f32;
    if mean <= 1e-9 {
        return None;
    }
    // A floor keeps every direction reachable by the shadow rays.
    for w in &mut weights {
        *w += 0.05 * mean;
    }
    let rows: Vec<f32> = weights
        .chunks(ENV_W as usize)
        .map(|r| r.iter().sum())
        .collect();
    let total: f32 = rows.iter().sum();
    let mut out = Vec::with_capacity((ENV_H + ENV_W * ENV_H) as usize);
    cumulate(&rows, total, &mut out);
    for r in weights.chunks(ENV_W as usize) {
        cumulate(r, r.iter().sum(), &mut out);
    }
    Some(out)
}

/// Appends the running sum of `values / total`, its last entry exactly 1.
fn cumulate(values: &[f32], total: f32, out: &mut Vec<f32>) {
    let start = out.len();
    let mut run = 0.0;
    for v in values {
        run += v / total;
        out.push(run);
    }
    if let Some(last) = out.get_mut(start + values.len() - 1) {
        *last = 1.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use space3d_spacekit::WorldParams;

    fn scene(world: Option<WorldParams>) -> PtScene {
        PtScene {
            world,
            ..PtScene::default()
        }
    }

    #[test]
    fn no_world_or_no_nebula_gives_no_table() {
        assert!(table(&scene(None)).is_none());
        let dark = WorldParams {
            nebula_amount: 0.0,
            ..WorldParams::default()
        };
        assert!(table(&scene(Some(dark))).is_none());
        let off = WorldParams {
            light_intensity: 0.0,
            ..WorldParams::default()
        };
        assert!(table(&scene(Some(off))).is_none());
    }

    #[test]
    fn the_table_is_a_pair_of_cumulative_distributions() {
        let t = table(&scene(Some(WorldParams::default()))).expect("table");
        assert_eq!(t.len(), (ENV_H + ENV_W * ENV_H) as usize);
        let (rows, cells) = t.split_at(ENV_H as usize);
        assert!(rows.windows(2).all(|p| p[0] < p[1]));
        assert_eq!(rows[ENV_H as usize - 1], 1.0);
        for row in cells.chunks(ENV_W as usize) {
            assert!(row.windows(2).all(|p| p[0] < p[1]));
            assert_eq!(row[ENV_W as usize - 1], 1.0);
        }
    }

    #[test]
    fn invalid_worlds_are_ignored() {
        let bad = WorldParams {
            nebula_scale: f32::NAN,
            ..WorldParams::default()
        };
        assert!(table(&scene(Some(bad))).is_none());
        assert_eq!(params(&scene(Some(bad))), [0.0; 20]);
    }
}
