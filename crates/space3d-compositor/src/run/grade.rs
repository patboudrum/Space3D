//! The colour grading nodes: curves (through a lookup table) and split-toning.

use wgpu::Texture;

use super::Run;
use crate::curve::{CURVE_SAMPLES, Curve};
use crate::gpu::params;
use crate::graph::NodeId;
use crate::kind::NodeKind;

/// A gain that keeps the brightness: the tint divided by its average (white if it has none).
fn neutral_gain(tint: [f32; 3]) -> [f32; 3] {
    let tint = tint.map(|v| v.max(0.0));
    let mean = tint.iter().sum::<f32>() / 3.0;
    if mean <= 1e-6 {
        return [1.0; 3];
    }
    tint.map(|v| v / mean)
}

/// The three channels' curves, each after the master one, as `CURVE_SAMPLES` rows of RGBA.
fn table(master: &Curve, channels: [&Curve; 3]) -> Vec<f32> {
    let master = master.normalized();
    let baked = channels.map(|c| {
        let c = c.normalized();
        (0..CURVE_SAMPLES)
            .map(|i| {
                let x = i as f32 / (CURVE_SAMPLES - 1) as f32;
                c.eval(master.eval(x))
            })
            .collect::<Vec<f32>>()
    });
    (0..CURVE_SAMPLES)
        .flat_map(|i| [baked[0][i], baked[1][i], baked[2][i], 1.0])
        .collect()
}

impl Run<'_> {
    /// The image of `from` run through the curves of the node.
    pub(crate) fn curves(&mut self, kind: &NodeKind, from: Option<NodeId>) -> Texture {
        let NodeKind::Curves {
            master,
            red,
            green,
            blue,
        } = kind
        else {
            unreachable!("only curves nodes come here");
        };
        let image = self.input(from);
        let lut = self.compositor.upload(
            [CURVE_SAMPLES as u32, 1],
            &table(master, [red, green, blue]),
        );
        let pipeline = self.compositor.grade.curves.clone();
        let out = self.dispatch(&pipeline, params([]), &image, &lut);
        self.release(from);
        out
    }

    /// The image of `from` with its shadows and highlights tinted.
    pub(crate) fn split_tone(&mut self, kind: &NodeKind, from: Option<NodeId>) -> Texture {
        let NodeKind::SplitTone {
            shadows,
            highlights,
            balance,
            strength,
        } = *kind
        else {
            unreachable!("only split-tone nodes come here");
        };
        let [s, h] = [shadows, highlights].map(neutral_gain);
        let values = params([s[0], s[1], s[2], balance, h[0], h[1], h[2], strength]);
        let pipeline = self.compositor.grade.split_tone.clone();
        self.pass(&pipeline, values, &[from])
    }
}
