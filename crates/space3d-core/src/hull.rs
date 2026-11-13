//! Procedural hull settings of a [`Material`](crate::Material): panel plating, panel lines, wear
//! and dirt, evaluated per pixel by the real-time shader on the object's triplanar UVs.
//!
//! All strengths are `0..=1` and `0` switches a layer off; a block whose strengths are all zero
//! is "off" and leaves the material exactly as the plain PBR model draws it.

use std::ops::RangeInclusive;

/// Range of the plate size, in local units of the object.
pub const PLATE_SIZE_RANGE: RangeInclusive<f32> = 0.02..=100.0;
/// Largest panel line width, as a fraction of the plate size.
pub const MAX_LINE_WIDTH: f32 = 0.25;
/// Largest seed (an integer the shader reads exactly).
pub const MAX_HULL_SEED: u32 = 1 << 20;

/// Procedural hull layers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hull {
    /// Strength of the panel lines (grooves between plates), `0..=1`.
    pub plates: f32,
    /// Edge of one plate, in local units ([`PLATE_SIZE_RANGE`]).
    pub plate_size: f32,
    /// Panel line width as a fraction of the plate size, `0..=`[`MAX_LINE_WIDTH`].
    pub line_width: f32,
    /// How much each plate differs in tone and gloss from its neighbours, `0..=1`.
    pub variation: f32,
    /// Paint chipped down to bare metal, mostly along plate edges, `0..=1`.
    pub wear: f32,
    /// Grime and streaks gathering in the panel lines, `0..=1`.
    pub dirt: f32,
    /// Seed of the pattern: another seed gives another plate layout (`0..=`[`MAX_HULL_SEED`]).
    pub seed: u32,
}

impl Hull {
    /// No procedural layer.
    pub const OFF: Hull = Hull {
        plates: 0.0,
        plate_size: 2.0,
        line_width: 0.03,
        variation: 0.0,
        wear: 0.0,
        dirt: 0.0,
        seed: 0,
    };

    /// `true` when at least one layer has a non-zero strength.
    pub fn is_active(&self) -> bool {
        self.plates > 0.0 || self.variation > 0.0 || self.wear > 0.0 || self.dirt > 0.0
    }

    /// Checks every field against its documented range (and rejects NaN / infinity).
    pub fn validate(&self) -> Result<(), String> {
        let unit = |v: f32| (0.0..=1.0).contains(&v);
        if ![self.plates, self.variation, self.wear, self.dirt]
            .into_iter()
            .all(unit)
        {
            return Err("hull plates, variation, wear and dirt must be in 0..1".into());
        }
        if !PLATE_SIZE_RANGE.contains(&self.plate_size) {
            return Err(format!(
                "plate size must be in {}..{}",
                PLATE_SIZE_RANGE.start(),
                PLATE_SIZE_RANGE.end()
            ));
        }
        if !(0.0..=MAX_LINE_WIDTH).contains(&self.line_width) {
            return Err(format!("line width must be in 0..{MAX_LINE_WIDTH}"));
        }
        if self.seed > MAX_HULL_SEED {
            return Err(format!("hull seed must be at most {MAX_HULL_SEED}"));
        }
        Ok(())
    }
}

impl Default for Hull {
    fn default() -> Self {
        Self::OFF
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_is_valid_and_inactive() {
        assert_eq!(Hull::OFF.validate(), Ok(()));
        assert!(!Hull::OFF.is_active());
    }

    #[test]
    fn any_strength_activates_and_bad_values_are_refused() {
        for f in [
            |h: &mut Hull| h.plates = 0.1,
            |h: &mut Hull| h.variation = 0.1,
            |h: &mut Hull| h.wear = 0.1,
            |h: &mut Hull| h.dirt = 0.1,
        ] {
            let mut h = Hull::OFF;
            f(&mut h);
            assert!(h.is_active());
            assert_eq!(h.validate(), Ok(()));
        }
        type Change = fn(&mut Hull);
        let bad: [Change; 7] = [
            |h| h.plates = 1.5,
            |h| h.wear = f32::NAN,
            |h| h.dirt = -0.1,
            |h| h.plate_size = 0.0,
            |h| h.plate_size = f32::INFINITY,
            |h| h.line_width = 0.5,
            |h| h.seed = MAX_HULL_SEED + 1,
        ];
        for (i, change) in bad.iter().enumerate() {
            let mut h = Hull::OFF;
            change(&mut h);
            assert!(h.validate().is_err(), "case {i} was accepted");
        }
    }
}
