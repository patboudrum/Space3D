//! A tone curve: control points joined by a smooth monotone spline.

use serde::{Deserialize, Serialize};

/// The least distance between two control points along x (they stay strictly ordered).
pub const MIN_POINT_GAP: f32 = 0.002;

/// How many entries a baked curve has.
pub const CURVE_SAMPLES: usize = 256;

/// A curve from `0..=1` to `0..=1` through its control points. Left of the first point and right
/// of the last one it stays flat. The segments between points follow a monotone cubic
/// (Fritsch–Carlson): it passes exactly through every point and never overshoots them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Curve {
    /// `[x, y]` points, ordered by increasing `x`.
    pub points: Vec<[f32; 2]>,
}

impl Default for Curve {
    fn default() -> Self {
        Self::identity()
    }
}

impl Curve {
    /// The straight line from the bottom left to the top right.
    pub fn identity() -> Self {
        Self {
            points: vec![[0.0, 0.0], [1.0, 1.0]],
        }
    }

    /// Whether the curve leaves every value unchanged.
    pub fn is_identity(&self) -> bool {
        self.points.iter().all(|p| (p[0] - p[1]).abs() < 1e-6)
    }

    /// The same curve with its points clamped to the unit square, ordered by `x` and kept at
    /// least [`MIN_POINT_GAP`] apart (a point too close to the one before is dropped). Never
    /// empty: nothing at all gives the identity.
    pub fn normalized(&self) -> Self {
        let mut points: Vec<[f32; 2]> = self
            .points
            .iter()
            .filter(|p| p[0].is_finite() && p[1].is_finite())
            .map(|p| [p[0].clamp(0.0, 1.0), p[1].clamp(0.0, 1.0)])
            .collect();
        points.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut kept: Vec<[f32; 2]> = Vec::with_capacity(points.len());
        for p in points {
            if kept
                .last()
                .is_none_or(|last| p[0] - last[0] >= MIN_POINT_GAP)
            {
                kept.push(p);
            }
        }
        if kept.is_empty() {
            return Self::identity();
        }
        Self { points: kept }
    }

    /// The value of the curve at `x` (the curve is expected to be [`normalized`](Self::normalized)).
    pub fn eval(&self, x: f32) -> f32 {
        let p = &self.points;
        match p.len() {
            0 => return x,
            1 => return p[0][1],
            _ => {}
        }
        if x <= p[0][0] {
            return p[0][1];
        }
        let last = p.len() - 1;
        if x >= p[last][0] {
            return p[last][1];
        }
        let i = p.partition_point(|q| q[0] <= x) - 1;
        let h = p[i + 1][0] - p[i][0];
        let t = (x - p[i][0]) / h;
        let (t2, t3) = (t * t, t * t * t);
        let (m0, m1) = (self.slope(i), self.slope(i + 1));
        (2.0 * t3 - 3.0 * t2 + 1.0) * p[i][1]
            + (t3 - 2.0 * t2 + t) * h * m0
            + (-2.0 * t3 + 3.0 * t2) * p[i + 1][1]
            + (t3 - t2) * h * m1
    }

    /// The slope of the spline at point `i`: the harmonic mean of the slopes on both sides
    /// (0 where they differ in sign or one is flat, which stops the overshoot).
    fn slope(&self, i: usize) -> f32 {
        let p = &self.points;
        let secant = |a: usize| (p[a + 1][1] - p[a][1]) / (p[a + 1][0] - p[a][0]);
        if i == 0 {
            return secant(0);
        }
        if i == p.len() - 1 {
            return secant(i - 1);
        }
        let (before, after) = (secant(i - 1), secant(i));
        if before * after <= 0.0 {
            return 0.0;
        }
        let (wa, wb) = (
            p[i + 1][0] - p[i][0] + 2.0 * (p[i][0] - p[i - 1][0]),
            2.0 * (p[i + 1][0] - p[i][0]) + p[i][0] - p[i - 1][0],
        );
        (wa + wb) / (wa / before + wb / after)
    }

    /// The curve sampled at `n` evenly spaced values from 0 to 1.
    pub fn bake(&self, n: usize) -> Vec<f32> {
        let curve = self.normalized();
        (0..n)
            .map(|i| curve.eval(i as f32 / (n - 1).max(1) as f32))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn curve(points: &[[f32; 2]]) -> Curve {
        Curve {
            points: points.to_vec(),
        }
    }

    #[test]
    fn the_identity_changes_nothing_and_a_bent_curve_is_not_the_identity() {
        let c = Curve::identity();
        assert!(c.is_identity());
        for x in [0.0, 0.1, 0.5, 0.93, 1.0] {
            assert!((c.eval(x) - x).abs() < 1e-6, "{x}");
        }
        assert!(!curve(&[[0.0, 0.0], [0.5, 0.7], [1.0, 1.0]]).is_identity());
    }

    #[test]
    fn it_passes_through_every_point_and_stays_flat_outside_them() {
        let c = curve(&[[0.1, 0.2], [0.4, 0.3], [0.6, 0.9], [0.9, 0.95]]);
        for p in &c.points {
            assert!((c.eval(p[0]) - p[1]).abs() < 1e-5, "{p:?}");
        }
        assert_eq!(c.eval(0.0), 0.2);
        assert_eq!(c.eval(1.0), 0.95);
    }

    #[test]
    fn between_rising_points_it_rises_and_never_overshoots() {
        // A sharp knee: a cubic through these would ring above 0.5 and below 0.
        let c = curve(&[[0.0, 0.0], [0.4, 0.05], [0.5, 0.5], [0.6, 0.95], [1.0, 1.0]]);
        let mut previous = c.eval(0.0);
        for i in 1..=1000 {
            let v = c.eval(i as f32 / 1000.0);
            assert!(v >= previous - 1e-6, "falls at {i}: {previous} -> {v}");
            assert!((0.0..=1.0).contains(&v), "{v}");
            previous = v;
        }
    }

    #[test]
    fn a_peak_is_not_overshot() {
        let c = curve(&[[0.0, 0.0], [0.3, 1.0], [1.0, 0.0]]);
        for i in 0..=1000 {
            let v = c.eval(i as f32 / 1000.0);
            assert!((-1e-6..=1.0 + 1e-6).contains(&v), "{i}: {v}");
        }
    }

    #[test]
    fn a_falling_curve_inverts() {
        let c = curve(&[[0.0, 1.0], [1.0, 0.0]]);
        assert!((c.eval(0.25) - 0.75).abs() < 1e-6);
    }

    #[test]
    fn normalizing_orders_clamps_and_drops_points_that_are_too_close() {
        let c = curve(&[
            [0.9, 2.0],
            [-1.0, 0.1],
            [0.5, 0.5],
            [0.5005, 0.6],
            [f32::NAN, 0.0],
        ])
        .normalized();
        assert_eq!(c.points, vec![[0.0, 0.1], [0.5, 0.5], [0.9, 1.0]]);
        assert_eq!(curve(&[]).normalized(), Curve::identity());
    }

    #[test]
    fn baking_samples_both_ends_and_has_the_asked_length() {
        let baked = curve(&[[0.0, 0.25], [1.0, 0.75]]).bake(CURVE_SAMPLES);
        assert_eq!(baked.len(), CURVE_SAMPLES);
        assert!((baked[0] - 0.25).abs() < 1e-6);
        assert!((baked[CURVE_SAMPLES - 1] - 0.75).abs() < 1e-6);
    }

    #[test]
    fn it_round_trips_through_json() {
        let c = curve(&[[0.0, 0.1], [0.3, 0.2], [1.0, 1.0]]);
        let back: Curve = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
    }
}
