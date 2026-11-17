//! Look presets: ready-made graphs that dress the render's picture in one click.
//!
//! A look is plain data, a [`Graph`] like any other: applying one replaces the graph, and the
//! nodes can then be tuned by hand. Every look reads the `image` source only (no data pass), so
//! it applies to any render, path-traced or not.

use crate::curve::Curve;
use crate::gradient::GradientShape;
use crate::graph::{Graph, NodeId};
use crate::kind::{GlareMode, IMAGE_SOURCE, NodeKind};
use crate::mask::BlendMode;

/// A shipped look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// Syd Mead / John Berkey: flat painted colour, warm streaks, split-toned, grainy.
    RetroBerkey,
    /// Crisp and cool: sharp edges, soft bloom, teal shadows and orange highlights.
    CinematicHardSurface,
    /// A warm horizon glow over a violet sky, amber highlights and a soft bloom.
    SunsetMegacity,
}

impl Look {
    /// Every look, in the order of a list.
    pub const ALL: [Look; 3] = [
        Self::RetroBerkey,
        Self::CinematicHardSurface,
        Self::SunsetMegacity,
    ];

    /// A stable name, for files and tests.
    pub fn id(self) -> &'static str {
        match self {
            Self::RetroBerkey => "retro-berkey",
            Self::CinematicHardSurface => "cinematic-hard-surface",
            Self::SunsetMegacity => "sunset-megacity",
        }
    }

    /// The graph of the look: the render's picture, the look's nodes, then the output.
    pub fn graph(self) -> Graph {
        let mut chain = Chain::new();
        match self {
            Self::RetroBerkey => retro_berkey(&mut chain),
            Self::CinematicHardSurface => cinematic(&mut chain),
            Self::SunsetMegacity => sunset(&mut chain),
        }
        chain.finish()
    }
}

/// A graph being laid out left to right, each node fed by the one before.
struct Chain {
    graph: Graph,
    last: NodeId,
    x: f32,
}

const STEP: f32 = 250.0;

impl Chain {
    fn new() -> Self {
        let mut graph = Graph::empty();
        let last = graph.add(NodeKind::Source {
            name: IMAGE_SOURCE.into(),
        });
        graph.set_position(last, [20.0, 30.0]).expect("just added");
        Self {
            graph,
            last,
            x: 20.0,
        }
    }

    /// Adds `kind` after the last node, on the main row.
    fn push(&mut self, kind: NodeKind) -> NodeId {
        let id = self.place(kind, 30.0);
        self.graph.connect(id, 0, self.last).expect("a chain");
        self.last = id;
        id
    }

    /// Adds a node that is not part of the chain, `row` pixels down, at the next column.
    fn side(&mut self, kind: NodeKind, row: f32) -> NodeId {
        self.place_at(kind, self.x + STEP, row)
    }

    /// A mix of the last node (base) and `layer`; the chain goes on from the mix.
    fn mix(&mut self, mode: BlendMode, factor: f32, layer: NodeId) {
        let id = self.place(NodeKind::Mix { mode, factor }, 30.0);
        self.graph.connect(id, 0, self.last).expect("a chain");
        self.graph.connect(id, 1, layer).expect("a layer");
        self.last = id;
    }

    fn place(&mut self, kind: NodeKind, row: f32) -> NodeId {
        self.x += STEP;
        self.place_at(kind, self.x, row)
    }

    fn place_at(&mut self, kind: NodeKind, x: f32, y: f32) -> NodeId {
        let id = self.graph.add(kind);
        self.graph.set_position(id, [x, y]).expect("just added");
        id
    }

    fn finish(mut self) -> Graph {
        self.push(NodeKind::Output);
        self.graph
    }
}

/// A gentle S: the darks sink and the lights lift around the middle.
fn s_curve(amount: f32) -> Curve {
    Curve {
        points: vec![
            [0.0, 0.0],
            [0.25, 0.25 - 0.08 * amount],
            [0.75, 0.75 + 0.08 * amount],
            [1.0, 1.0],
        ],
    }
}

fn curves(master: Curve) -> NodeKind {
    NodeKind::Curves {
        master,
        red: Curve::identity(),
        green: Curve::identity(),
        blue: Curve::identity(),
    }
}

/// Flat painted colour, then an orange anamorphic streak (after the painting: it would wipe
/// small bright details out), cream-and-teal tones, a dark rim and grain.
fn retro_berkey(c: &mut Chain) {
    c.push(NodeKind::Exposure { stops: 0.2 });
    c.push(NodeKind::Paint {
        radius: 3.0,
        flatness: 6.0,
        strength: 0.75,
    });
    c.push(NodeKind::Saturation { amount: 1.25 });
    c.push(curves(s_curve(1.0)));
    c.push(NodeKind::SplitTone {
        shadows: [0.55, 0.8, 1.0],
        highlights: [1.0, 0.82, 0.6],
        balance: 0.0,
        strength: 0.8,
    });
    c.push(NodeKind::Glare {
        mode: GlareMode::Streaks,
        threshold: 0.8,
        intensity: 0.8,
        size: 0.35,
        angle: 0.0,
        directions: 1,
        tint: [1.0, 0.45, 0.12],
    });
    c.push(NodeKind::Vignette {
        strength: 1.0,
        radius: 0.5,
    });
    c.push(NodeKind::Grain {
        amount: 0.06,
        size: 1.5,
        seed: 7,
    });
}

/// Sharp edges, a faint cool bloom, the teal-and-orange palette, a hint of lens fringe.
fn cinematic(c: &mut Chain) {
    c.push(NodeKind::Sharpen {
        amount: 0.8,
        radius: 1.2,
    });
    c.push(NodeKind::Glare {
        mode: GlareMode::Bloom,
        threshold: 1.5,
        intensity: 0.35,
        size: 0.06,
        angle: 0.0,
        directions: 1,
        tint: [0.8, 0.9, 1.0],
    });
    c.push(curves(s_curve(1.5)));
    c.push(NodeKind::SplitTone {
        shadows: [0.7, 0.9, 1.0],
        highlights: [1.0, 0.88, 0.7],
        balance: 0.0,
        strength: 0.6,
    });
    c.push(NodeKind::Saturation { amount: 0.9 });
    c.push(NodeKind::ChromaticAberration { amount: 0.004 });
    c.push(NodeKind::Vignette {
        strength: 1.2,
        radius: 0.45,
    });
    c.push(NodeKind::Grain {
        amount: 0.04,
        size: 1.0,
        seed: 11,
    });
}

/// A sunset gradient (warm at the bottom, violet at the top) laid over the picture, amber
/// highlights, a warm bloom.
fn sunset(c: &mut Chain) {
    c.push(NodeKind::Exposure { stops: 0.3 });
    c.push(NodeKind::Saturation { amount: 1.15 });
    let sky = c.side(
        NodeKind::Gradient {
            shape: GradientShape::Linear,
            angle: 90.0,
            center: [0.5, 0.5],
            length: 1.0,
            start: [1.0, 0.3, 0.06],
            end: [0.12, 0.04, 0.3],
            mask: false,
            invert: false,
        },
        170.0,
    );
    c.mix(BlendMode::SoftLight, 0.6, sky);
    c.push(NodeKind::SplitTone {
        shadows: [0.75, 0.65, 1.0],
        highlights: [1.0, 0.72, 0.42],
        balance: 0.0,
        strength: 0.7,
    });
    c.push(NodeKind::Glare {
        mode: GlareMode::Bloom,
        threshold: 1.0,
        intensity: 0.6,
        size: 0.1,
        angle: 0.0,
        directions: 1,
        tint: [1.0, 0.6, 0.3],
    });
    c.push(NodeKind::Vignette {
        strength: 1.0,
        radius: 0.5,
    });
    c.push(NodeKind::Grain {
        amount: 0.04,
        size: 1.0,
        seed: 3,
    });
}
