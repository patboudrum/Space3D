//! Procedural emission map of a [`Material`](crate::Material): which parts of a surface glow.
//!
//! A plain material glows uniformly. An [`EmissionMap`] cuts the surface (the object's triplanar
//! UVs, in local units) into rows of lit **bands** or a grid of **windows**, each window being on
//! or off by a seeded hash. Unlit windows stay dark glass. The map only scales the material's
//! emission colour and strength, so [`EmissionPattern::Solid`] is exactly the uniform glow.

use std::ops::RangeInclusive;

/// Range of the cell size (one window or band period), in local units of the object.
pub const CELL_SIZE_RANGE: RangeInclusive<f32> = 0.02..=100.0;
/// Range of the window aspect ratio (width / height).
pub const ASPECT_RANGE: RangeInclusive<f32> = 0.25..=4.0;
/// Range of the window fill (window size as a fraction of its cell).
pub const FILL_RANGE: RangeInclusive<f32> = 0.05..=1.0;
/// Largest seed (an integer the shader reads exactly).
pub const MAX_EMISSION_SEED: u32 = 1 << 20;

/// How the emission is laid out on the surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EmissionPattern {
    /// The whole surface glows (the plain emissive material).
    #[default]
    Solid,
    /// Continuous light strips: rows repeating every cell, each on or off.
    Bands,
    /// A grid of rectangular windows, each on or off.
    Windows,
}

impl EmissionPattern {
    /// Every pattern, in menu order.
    pub const ALL: [EmissionPattern; 3] = [
        EmissionPattern::Solid,
        EmissionPattern::Bands,
        EmissionPattern::Windows,
    ];

    /// Stable id (project files, translation keys).
    pub fn id(self) -> &'static str {
        match self {
            EmissionPattern::Solid => "solid",
            EmissionPattern::Bands => "bands",
            EmissionPattern::Windows => "windows",
        }
    }

    /// The pattern called `id`.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.id() == id)
    }
}

/// Procedural emission layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmissionMap {
    /// Layout of the lit areas.
    pub pattern: EmissionPattern,
    /// Height of one cell (window row or band period), in local units ([`CELL_SIZE_RANGE`]).
    pub cell_size: f32,
    /// Width / height of a window cell ([`ASPECT_RANGE`]); unused by bands.
    pub aspect: f32,
    /// Window (or band) size as a fraction of its cell ([`FILL_RANGE`]).
    pub fill: f32,
    /// Fraction of the windows (or band rows) that are lit, `0..=1`.
    pub lit: f32,
    /// How much the brightness of lit windows differs from one to the next, `0..=1`.
    pub variation: f32,
    /// Seed of the on / off pattern (`0..=`[`MAX_EMISSION_SEED`]).
    pub seed: u32,
}

impl EmissionMap {
    /// Uniform glow: no map.
    pub const SOLID: EmissionMap = EmissionMap {
        pattern: EmissionPattern::Solid,
        cell_size: 0.5,
        aspect: 1.5,
        fill: 0.6,
        lit: 0.7,
        variation: 0.3,
        seed: 0,
    };

    /// `true` when the pattern restricts the glow to part of the surface.
    pub fn is_active(&self) -> bool {
        self.pattern != EmissionPattern::Solid
    }

    /// Checks every field against its documented range (and rejects NaN / infinity).
    pub fn validate(&self) -> Result<(), String> {
        let unit = |v: f32| (0.0..=1.0).contains(&v);
        if !unit(self.lit) || !unit(self.variation) {
            return Err("emission lit fraction and variation must be in 0..1".into());
        }
        if !CELL_SIZE_RANGE.contains(&self.cell_size) {
            return Err(format!(
                "emission cell size must be in {}..{}",
                CELL_SIZE_RANGE.start(),
                CELL_SIZE_RANGE.end()
            ));
        }
        if !ASPECT_RANGE.contains(&self.aspect) {
            return Err(format!(
                "emission aspect must be in {}..{}",
                ASPECT_RANGE.start(),
                ASPECT_RANGE.end()
            ));
        }
        if !FILL_RANGE.contains(&self.fill) {
            return Err(format!(
                "emission fill must be in {}..{}",
                FILL_RANGE.start(),
                FILL_RANGE.end()
            ));
        }
        if self.seed > MAX_EMISSION_SEED {
            return Err(format!("emission seed must be at most {MAX_EMISSION_SEED}"));
        }
        Ok(())
    }
}

impl Default for EmissionMap {
    fn default() -> Self {
        Self::SOLID
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solid_is_valid_and_inactive() {
        assert_eq!(EmissionMap::SOLID.validate(), Ok(()));
        assert!(!EmissionMap::SOLID.is_active());
    }

    #[test]
    fn pattern_ids_round_trip() {
        for p in EmissionPattern::ALL {
            assert_eq!(EmissionPattern::from_id(p.id()), Some(p));
        }
        assert_eq!(EmissionPattern::from_id("lasers"), None);
    }

    #[test]
    fn bad_values_are_refused() {
        type Change = fn(&mut EmissionMap);
        let bad: [Change; 9] = [
            |e| e.lit = 1.5,
            |e| e.variation = f32::NAN,
            |e| e.cell_size = 0.0,
            |e| e.cell_size = f32::INFINITY,
            |e| e.aspect = 0.0,
            |e| e.aspect = 9.0,
            |e| e.fill = 0.0,
            |e| e.fill = 1.5,
            |e| e.seed = MAX_EMISSION_SEED + 1,
        ];
        for (i, change) in bad.iter().enumerate() {
            let mut e = EmissionMap {
                pattern: EmissionPattern::Windows,
                ..EmissionMap::SOLID
            };
            change(&mut e);
            assert!(e.validate().is_err(), "case {i} was accepted");
        }
    }
}
