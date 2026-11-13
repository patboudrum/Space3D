//! Asteroid fields and belts: where the rocks go.
//!
//! [`asteroid_layout`] is a pure function of the [`FieldParams`] and a seed: rock `i` is drawn
//! from its own hash stream, so the result never depends on iteration order and every OS gets
//! the same field. Positions are relative to the field's centre (the node's origin); the field
//! lies around the `y` axis like the rings of a planet.

use std::f64::consts::TAU;

use thiserror::Error;

use crate::sky::value_noise;
use crate::world::{splitmix, unit};

/// Most rocks one field may hold (the viewport culls and instances them every frame).
pub const MAX_ROCKS: u32 = 250_000;

/// Why a [`FieldParams`] was refused.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum FieldError {
    /// A number is NaN, infinite or outside its range (the field name is given).
    #[error("asteroid field parameter `{0}` is out of range")]
    OutOfRange(&'static str),
}

/// The overall shape of a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FieldShape {
    /// A flat ring between an inner and an outer radius, like the main belt.
    Belt,
    /// A ball of rocks, like a debris cloud or a Trojan swarm.
    Cloud,
}

impl FieldShape {
    /// Every shape, in menu order.
    pub const ALL: [FieldShape; 2] = [FieldShape::Belt, FieldShape::Cloud];

    /// Stable lowercase id (project files, i18n keys).
    pub fn id(self) -> &'static str {
        match self {
            Self::Belt => "belt",
            Self::Cloud => "cloud",
        }
    }

    /// Reverse of [`FieldShape::id`].
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }
}

/// Everything that defines a field. Lengths are in world units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FieldParams {
    /// Ring or ball.
    pub shape: FieldShape,
    /// Number of rocks, `1..=`[`MAX_ROCKS`].
    pub count: u32,
    /// Outer radius of the belt, or radius of the cloud, `1..=1e6`.
    pub radius: f64,
    /// Belt: inner radius as a share of the outer one, `0..=0.95` (ignored by a cloud).
    pub inner: f64,
    /// Belt: height of the ring as a share of its width; cloud: flattening (0 = round ball,
    /// 1 = a thin disc), `0..=1`.
    pub thickness: f64,
    /// Radius of the smallest rock, `0.001..=1e4`.
    pub min_size: f64,
    /// Radius of the biggest rock, `min_size..=1e4`.
    pub max_size: f64,
    /// How much denser the field is in some places than in others, `0..=1`.
    pub clumping: f64,
    /// How elongated the rocks are, `0..=1` (0 = all round).
    pub elongation: f64,
    /// Number of different rock models the instances share, `1..=16`.
    pub variants: u32,
}

impl Default for FieldParams {
    /// A medium belt of a few thousand rocks.
    fn default() -> Self {
        Self {
            shape: FieldShape::Belt,
            count: 5_000,
            radius: 400.0,
            inner: 0.6,
            thickness: 0.15,
            min_size: 0.4,
            max_size: 4.0,
            clumping: 0.5,
            elongation: 0.35,
            variants: 6,
        }
    }
}

impl FieldParams {
    /// Checks every number against its range.
    pub fn validate(&self) -> Result<(), FieldError> {
        let float = |name, v: f64, lo: f64, hi: f64| {
            if v.is_finite() && (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(FieldError::OutOfRange(name))
            }
        };
        if !(1..=MAX_ROCKS).contains(&self.count) {
            return Err(FieldError::OutOfRange("count"));
        }
        if !(1..=16).contains(&self.variants) {
            return Err(FieldError::OutOfRange("variants"));
        }
        float("radius", self.radius, 1.0, 1e6)?;
        float("inner", self.inner, 0.0, 0.95)?;
        float("thickness", self.thickness, 0.0, 1.0)?;
        float("min_size", self.min_size, 1e-3, 1e4)?;
        float("max_size", self.max_size, self.min_size, 1e4)?;
        float("clumping", self.clumping, 0.0, 1.0)?;
        float("elongation", self.elongation, 0.0, 1.0)
    }

    /// Side of the box that holds the field (rocks excluded), for framing the camera.
    pub fn extent(&self) -> f64 {
        self.radius * 2.0
    }
}

/// One rock of a field, relative to the field's centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RockPlacement {
    /// Position.
    pub position: [f64; 3],
    /// Orientation as a unit quaternion `(x, y, z, w)`.
    pub rotation: [f32; 4],
    /// Scale along the rock's own axes (radius of the unit rock model times this).
    pub scale: [f32; 3],
    /// Which rock model to draw, `0..variants`.
    pub variant: u32,
}

/// Where the rocks of the field go. Fails only if `params` is invalid.
pub fn asteroid_layout(params: &FieldParams, seed: u64) -> Result<Vec<RockPlacement>, FieldError> {
    params.validate()?;
    let offset = noise_offset(seed);
    Ok((0..u64::from(params.count))
        .map(|i| rock(params, seed, i, offset))
        .collect())
}

/// A seed-dependent shift of the density noise.
fn noise_offset(seed: u64) -> [f32; 3] {
    let mut s = seed ^ 0xA57E_201D;
    [0, 1, 2].map(|_| unit(&mut s) * 64.0)
}

/// Density of the field around `p` in `0..=1` (what `clumping` modulates).
fn density(p: [f64; 3], radius: f64, offset: [f32; 3]) -> f32 {
    let q = |i: usize| (p[i] / radius * 3.0) as f32 + offset[i];
    let n = value_noise([q(0), q(1), q(2)]);
    ((n - 0.25) * 2.0).clamp(0.0, 1.0)
}

fn rock(params: &FieldParams, seed: u64, index: u64, offset: [f32; 3]) -> RockPlacement {
    // Every rock has its own stream: independent of the others, whatever the count.
    let mut state = seed ^ index.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    splitmix(&mut state);
    let draw = |s: &mut u64| f64::from(unit(s));
    let mut position = [0.0; 3];
    // A few tries at a place dense enough; the last one is kept, so the loop is bounded.
    for attempt in 0..6 {
        position = place(params, &mut state);
        let keep =
            1.0 - params.clumping * f64::from(1.0 - density(position, params.radius, offset));
        if draw(&mut state) <= keep || attempt == 5 {
            break;
        }
    }
    // Many small rocks, few big ones.
    let t = draw(&mut state).powi(3);
    let size = params.min_size * (params.max_size / params.min_size).powf(t);
    let stretch = |s: &mut u64| 1.0 + params.elongation * 1.2 * draw(s);
    let (a, b) = (stretch(&mut state), stretch(&mut state));
    let flat = 1.0 / a.max(b).max(1.0);
    let scale = [
        (size * a) as f32,
        (size * flat.max(0.45)) as f32,
        (size * b) as f32,
    ];
    let rotation = random_rotation(&mut state);
    let variant = (splitmix(&mut state) % u64::from(params.variants)) as u32;
    RockPlacement {
        position,
        rotation,
        scale,
        variant,
    }
}

/// A point of the shape (uniform in volume).
fn place(params: &FieldParams, state: &mut u64) -> [f64; 3] {
    let draw = |s: &mut u64| f64::from(unit(s));
    match params.shape {
        FieldShape::Belt => {
            let outer = params.radius;
            let inner = outer * params.inner;
            let r = (inner * inner + draw(state) * (outer * outer - inner * inner)).sqrt();
            let angle = draw(state) * TAU;
            let half = (outer - inner) * params.thickness * 0.5;
            // Two draws added: most rocks near the plane, a few higher.
            let y = (draw(state) + draw(state) - 1.0) * half;
            [r * angle.cos(), y, r * angle.sin()]
        }
        FieldShape::Cloud => {
            let r = params.radius * draw(state).cbrt();
            let z = draw(state) * 2.0 - 1.0;
            let angle = draw(state) * TAU;
            let ring = (1.0 - z * z).sqrt();
            let flatten = 1.0 - 0.9 * params.thickness;
            [
                r * ring * angle.cos(),
                r * z * flatten,
                r * ring * angle.sin(),
            ]
        }
    }
}

/// A uniformly random orientation (Shoemake's method).
fn random_rotation(state: &mut u64) -> [f32; 4] {
    let (u1, u2, u3) = (unit(state), unit(state), unit(state));
    let (a, b) = ((1.0 - u1).sqrt(), u1.sqrt());
    let tau = std::f32::consts::TAU;
    [
        a * (tau * u2).sin(),
        a * (tau * u2).cos(),
        b * (tau * u3).sin(),
        b * (tau * u3).cos(),
    ]
}
