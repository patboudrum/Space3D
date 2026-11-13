//! City layout (P3.7): where to put thousands of buildings, as data rather than geometry.
//!
//! A city is a square grid of blocks separated by streets; every block holds `lots x lots` lots,
//! each lot gets at most one building. A building is a [`Placement`]: a footprint position, a
//! quarter-turn, a scale *relative to the prototype* and the index of the prototype
//! ("variant") to instance. The renderer draws every variant once with GPU instancing, so a
//! 100 000-building city costs a few megabytes, not 100 000 meshes.
//!
//! Heights follow a smooth downtown profile (tall in the middle, low at the edge) with noise, and
//! taller buildings pick higher variants. Like every generator the result is a pure function of
//! `(params, seed)`: each block draws from its own forked stream, so the buildings of one block do
//! not depend on how many blocks came before it.

use serde::{Deserialize, Serialize};

use crate::generator::GenError;
use crate::rng::GenRng;

/// Most placements one city may contain (memory and time guard, ~56 MB at the limit).
pub const MAX_PLACEMENTS: usize = 1_000_000;

/// Shape of a city (see [`city_layout`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CityParams {
    /// Blocks along each side of the square grid (1..=512).
    pub blocks: u32,
    /// Lots along each side of a block (1..=4).
    pub lots: u32,
    /// Number of building prototypes to choose from (1..=32).
    pub variants: u32,
    /// Side of a lot, in world units.
    pub lot_size: f64,
    /// Width of the streets between blocks.
    pub street_width: f64,
    /// Width of the prototype buildings (their footprint at scale 1).
    pub prototype_width: f64,
    /// Height of the prototype buildings at scale 1.
    pub prototype_height: f64,
    /// Height of the lowest buildings (city edge).
    pub min_height: f64,
    /// Height of the tallest buildings (downtown).
    pub max_height: f64,
    /// Probability that a lot stays empty (0..=0.5).
    pub vacancy: f64,
}

impl Default for CityParams {
    fn default() -> Self {
        Self {
            blocks: 40,
            lots: 2,
            variants: 6,
            lot_size: 14.0,
            street_width: 10.0,
            prototype_width: 10.0,
            prototype_height: 30.0,
            min_height: 10.0,
            max_height: 140.0,
            vacancy: 0.05,
        }
    }
}

impl CityParams {
    /// Number of lots (an upper bound of the building count).
    pub fn lot_count(&self) -> u64 {
        u64::from(self.blocks).pow(2) * u64::from(self.lots).pow(2)
    }

    /// Side of the whole city, streets included.
    pub fn extent(&self) -> f64 {
        f64::from(self.blocks) * self.block_pitch() - self.street_width
    }

    /// Distance between the centres of two neighbouring blocks.
    pub(crate) fn block_pitch(&self) -> f64 {
        f64::from(self.lots) * self.lot_size + self.street_width
    }

    pub(crate) fn check(&self) -> Result<(), GenError> {
        let bad = |what: &str| Err(GenError::Recipe(format!("invalid city: {what}")));
        if !(1..=512).contains(&self.blocks) {
            return bad("blocks must be in 1..=512");
        }
        if !(1..=4).contains(&self.lots) {
            return bad("lots must be in 1..=4");
        }
        if !(1..=32).contains(&self.variants) {
            return bad("variants must be in 1..=32");
        }
        let positive = [
            self.lot_size,
            self.prototype_width,
            self.prototype_height,
            self.min_height,
        ];
        if positive.iter().any(|v| !v.is_finite() || *v <= 0.0) {
            return bad("sizes must be positive numbers");
        }
        if !self.street_width.is_finite() || self.street_width < 0.0 {
            return bad("street width must not be negative");
        }
        if !self.max_height.is_finite() || self.max_height < self.min_height {
            return bad("max height must be at least the min height");
        }
        if !(0.0..=0.5).contains(&self.vacancy) {
            return bad("vacancy must be in 0..=0.5");
        }
        let count = self.lot_count();
        if count > MAX_PLACEMENTS as u64 {
            return Err(GenError::TooManyParts {
                count: usize::try_from(count).unwrap_or(usize::MAX),
                max: MAX_PLACEMENTS,
            });
        }
        Ok(())
    }
}

/// One building of a city, in the city's own space (ground at `y = 0`, centred on the origin).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    /// Footprint centre, `x` and `z`.
    pub position: [f64; 2],
    /// Rotation around `+Y`, a multiple of a quarter turn (radians).
    pub yaw: f64,
    /// Scale of the prototype along `x`, `y`, `z`.
    pub scale: [f64; 3],
    /// Which prototype to draw (`0..variants`).
    pub variant: u32,
}

impl Placement {
    /// Height of the building, given the prototype's height.
    pub fn height(&self, prototype_height: f64) -> f64 {
        self.scale[1] * prototype_height
    }
}

/// Downtown profile: 1 at the centre of the grid, 0 at its corners.
fn downtown(blocks: u32, i: u32, j: u32) -> f64 {
    let half = (f64::from(blocks) - 1.0) * 0.5;
    if half <= 0.0 {
        return 1.0;
    }
    let (dx, dz) = ((f64::from(i) - half) / half, (f64::from(j) - half) / half);
    let d = ((dx * dx + dz * dz) * 0.5).sqrt();
    // t^1.5 from `sqrt` (exact in IEEE 754) rather than `powf`, whose last bit differs per libm.
    let t = (1.0 - d).clamp(0.0, 1.0);
    t * t.sqrt()
}

/// Lays the city out. Placements come block by block (row-major), lot by lot, so the order is
/// stable. Fails on invalid parameters or more than [`MAX_PLACEMENTS`] lots.
pub fn city_layout(params: &CityParams, seed: u64) -> Result<Vec<Placement>, GenError> {
    params.check()?;
    let root = GenRng::new(seed);
    let pitch = params.block_pitch();
    let origin = -(f64::from(params.blocks) - 1.0) * 0.5 * pitch;
    let lot_origin = -(f64::from(params.lots) - 1.0) * 0.5 * params.lot_size;
    let mut out = Vec::with_capacity(params.lot_count() as usize);
    for j in 0..params.blocks {
        for i in 0..params.blocks {
            let index = u64::from(j) * u64::from(params.blocks) + u64::from(i);
            let mut rng = root.fork("block", index);
            let centre = [origin + f64::from(i) * pitch, origin + f64::from(j) * pitch];
            let tall = downtown(params.blocks, i, j);
            for lz in 0..params.lots {
                for lx in 0..params.lots {
                    // Draw in a fixed order whether or not the lot is used.
                    let vacant = rng.chance(params.vacancy);
                    let noise = rng.range(0.55, 1.0);
                    let fill = rng.range(0.6, 0.92);
                    let turns = rng.int_range(0, 3) as f64;
                    let pick = rng.unit();
                    if vacant {
                        continue;
                    }
                    let level = (tall * noise).clamp(0.0, 1.0);
                    let height =
                        params.min_height + (params.max_height - params.min_height) * level;
                    let side = params.lot_size * fill / params.prototype_width;
                    // Taller buildings favour higher variants, with some mixing.
                    let rank = (level * 0.7 + pick * 0.3).clamp(0.0, 0.999_999);
                    out.push(Placement {
                        position: [
                            centre[0] + lot_origin + f64::from(lx) * params.lot_size,
                            centre[1] + lot_origin + f64::from(lz) * params.lot_size,
                        ],
                        yaw: turns * std::f64::consts::FRAC_PI_2,
                        scale: [side, height / params.prototype_height, side],
                        variant: (rank * f64::from(params.variants)) as u32,
                    });
                }
            }
        }
    }
    Ok(out)
}
