//! The glare node: threshold, a directional blur built from four widening passes, then an add.

use wgpu::Texture;

use super::Run;
use crate::gpu::params;
use crate::graph::NodeId;
use crate::kind::{GlareMode, MAX_GLARE_DIRECTIONS, NodeKind};

/// A chain is four passes of five taps, `unit * 5^i` apart. Looking ahead only, the taps reach
/// every whole multiple of `unit` up to `4 * (1 + 5 + 25 + 125)` without a gap or an overlap, so
/// a weight of `exp(-k * step / decay)` per tap gives exactly `exp(-distance / decay)` in all.
const AHEAD_UNITS: f32 = 624.0;
/// The same chain looking both ways reaches `-312..=312` units: a box of 625 units.
const BOX_UNITS: f32 = 625.0;
/// Boxes laid on top of each other to get a bell (three make a smooth one).
const BOXES: usize = 3;

impl Run<'_> {
    /// The image of `from` with light spilling from its bright parts added.
    pub(crate) fn glare(&mut self, kind: &NodeKind, from: Option<NodeId>) -> Texture {
        let NodeKind::Glare {
            mode,
            threshold,
            intensity,
            size,
            angle,
            directions,
            tint,
        } = *kind
        else {
            unreachable!("only glare nodes come here");
        };
        let image = self.input(from);
        let reach = (size.max(0.0) * self.size[0] as f32).max(1.0);
        let threshold_pass = self.compositor.glare.threshold.clone();
        let bright = self.dispatch(&threshold_pass, params([threshold]), &image, &image);
        let glow = match mode {
            GlareMode::Bloom => self.halo(&bright, reach),
            GlareMode::Streaks => {
                let count = directions.clamp(1, MAX_GLARE_DIRECTIONS);
                let mut sum: Option<Texture> = None;
                for j in 0..count {
                    let turn = (angle + 180.0 * j as f32 / count as f32).to_radians();
                    let streak = self.streak(&bright, [turn.cos(), -turn.sin()], reach);
                    sum = Some(match sum {
                        None => streak,
                        Some(before) => self.combine(before, streak, 1.0, 1.0),
                    });
                }
                sum.expect("at least one direction")
            }
        };
        self.recycle(bright);
        let add_pass = self.compositor.glare.add.clone();
        let add = params([intensity, 0.0, 0.0, 0.0, tint[0], tint[1], tint[2]]);
        let out = self.dispatch(&add_pass, add, &image, &glow);
        self.recycle(glow);
        self.release(from);
        out
    }

    /// `a` and `b` combined by the blend pass (`mode` 0 averages, 1 adds), both given back.
    fn combine(&mut self, a: Texture, b: Texture, factor: f32, mode: f32) -> Texture {
        let blend = self.compositor.mask.blend.clone();
        // No mask (the flag stays 0): the third binding only needs an image.
        let unused = self.black();
        let out = self.dispatch_with(&blend, params([factor, mode]), &a, &b, Some(&unused));
        self.recycle(a);
        self.recycle(b);
        out
    }

    /// A streak along `direction` fading like `exp(-distance / (reach / 4))`, both ways.
    fn streak(&mut self, src: &Texture, direction: [f32; 2], reach: f32) -> Texture {
        let unit = reach / AHEAD_UNITS;
        let decay = reach / 4.0;
        let forward = self.blur_chain(src, direction, unit, decay, 0.0);
        let back = self.blur_chain(src, direction.map(|v| -v), unit, decay, 0.0);
        self.combine(forward, back, 0.5, 0.0)
    }

    /// A round halo of standard deviation `reach / 3`: boxes along x then along y.
    fn halo(&mut self, src: &Texture, reach: f32) -> Texture {
        let sigma_units = BOX_UNITS * (BOXES as f32 / 12.0).sqrt();
        let unit = reach / 3.0 / sigma_units;
        let mut current: Option<Texture> = None;
        for axis in [[1.0, 0.0], [0.0, 1.0]] {
            for _ in 0..BOXES {
                let next = self.blur_chain(current.as_ref().unwrap_or(src), axis, unit, 0.0, -2.0);
                if let Some(done) = current.replace(next) {
                    self.recycle(done);
                }
            }
        }
        current.expect("boxes were laid")
    }

    /// `src` blurred along `direction` by four passes whose taps lie `unit * 5^i` pixels apart,
    /// the first tap being `first` taps from the pixel. `decay` > 0 weighs the taps
    /// exponentially (a length in pixels); 0 weighs them equally.
    fn blur_chain(
        &mut self,
        src: &Texture,
        direction: [f32; 2],
        unit: f32,
        decay: f32,
        first: f32,
    ) -> Texture {
        let blur = self.compositor.glare.blur.clone();
        let mut current: Option<Texture> = None;
        for i in 0..4 {
            let step = unit * 5f32.powi(i);
            let values = params([direction[0] * step, direction[1] * step, decay, first]);
            let input = current.as_ref().unwrap_or(src);
            let next = self.dispatch(&blur, values, input, input);
            if let Some(done) = current.replace(next) {
                self.recycle(done);
            }
        }
        current.expect("four passes ran")
    }
}
