//! The kitbash library: small surface details ("greebles") and the styles that pick among them.
//!
//! Every part stands on the plane `y = 0` and grows towards `+y`, so the scatter only has to
//! turn `+y` onto the face normal. A part is a pure function of `(kind, size, stream)`.

use glam::{DMat4, DVec3};
use space3d_mesh::primitives::{cone, cuboid, cylinder};
use space3d_mesh::{HalfEdgeMesh, MeshError};

use crate::parts::MeshBuilder;
use crate::rng::GenRng;

/// One kind of part of the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartKind {
    /// A plain box.
    Block,
    /// Two boxes, the smaller one on top.
    Stack,
    /// A pipe stub with a flange and a collar.
    Pipe,
    /// A vent: a low slab with parallel slats.
    Vent,
    /// A short mast with a base and a tip.
    Antenna,
}

/// Which parts a scatter draws from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GreebleStyle {
    /// A bit of everything.
    #[default]
    Mixed,
    /// Boxes and stacks of boxes (machinery, panels).
    Blocks,
    /// Pipe stubs (plumbing).
    Pipes,
    /// Vents.
    Vents,
    /// Masts (sensors, antennas).
    Antennas,
}

impl GreebleStyle {
    /// Every style, in menu order.
    pub const ALL: [GreebleStyle; 5] = [
        GreebleStyle::Mixed,
        GreebleStyle::Blocks,
        GreebleStyle::Pipes,
        GreebleStyle::Vents,
        GreebleStyle::Antennas,
    ];

    /// Stable id (the stem of the `greeble-style-<id>` i18n key).
    pub fn id(self) -> &'static str {
        match self {
            GreebleStyle::Mixed => "mixed",
            GreebleStyle::Blocks => "blocks",
            GreebleStyle::Pipes => "pipes",
            GreebleStyle::Vents => "vents",
            GreebleStyle::Antennas => "antennas",
        }
    }

    /// The style called `id`.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }

    /// The parts of this style, as a weighted list (a part listed twice is twice as likely).
    fn kinds(self) -> &'static [PartKind] {
        use PartKind::*;
        match self {
            GreebleStyle::Mixed => &[Block, Block, Stack, Pipe, Vent, Antenna],
            GreebleStyle::Blocks => &[Block, Stack],
            GreebleStyle::Pipes => &[Pipe],
            GreebleStyle::Vents => &[Vent],
            GreebleStyle::Antennas => &[Antenna],
        }
    }

    /// Picks one part kind.
    pub(crate) fn pick(self, rng: &mut GenRng) -> PartKind {
        let kinds = self.kinds();
        kinds[rng.index(kinds.len())]
    }
}

/// A built part and the radius of the circle (in the surface plane) that contains its footprint.
pub(crate) struct Part {
    pub mesh: HalfEdgeMesh,
    pub radius: f64,
}

/// A box standing on `y = 0`, centred on the vertical axis at `(x, z)`.
fn block(b: &mut MeshBuilder, size: DVec3, base: f64, at: (f64, f64)) -> Result<(), MeshError> {
    let mesh = cuboid(size)?;
    let to = DVec3::new(at.0, base + size.y * 0.5, at.1);
    b.push(&mesh, DMat4::from_translation(to));
    Ok(())
}

/// A cylinder standing on `y = base`.
fn drum(b: &mut MeshBuilder, radius: f64, height: f64, base: f64, n: u32) -> Result<(), MeshError> {
    let mesh = cylinder(radius, height, n)?;
    b.push(
        &mesh,
        DMat4::from_translation(DVec3::new(0.0, base + height * 0.5, 0.0)),
    );
    Ok(())
}

/// Builds a part of `kind` whose footprint is about `size` across.
pub(crate) fn build(kind: PartKind, size: f64, rng: &mut GenRng) -> Result<Part, MeshError> {
    let mut b = MeshBuilder::new();
    let radius = match kind {
        PartKind::Block => {
            let (w, d) = (size * rng.range(0.7, 1.0), size * rng.range(0.7, 1.0));
            block(
                &mut b,
                DVec3::new(w, size * rng.range(0.2, 0.7), d),
                0.0,
                (0.0, 0.0),
            )?;
            0.5 * w.hypot(d)
        }
        PartKind::Stack => {
            let (w, d) = (size * rng.range(0.8, 1.0), size * rng.range(0.8, 1.0));
            let h = size * rng.range(0.2, 0.4);
            block(&mut b, DVec3::new(w, h, d), 0.0, (0.0, 0.0))?;
            let top = DVec3::new(w * 0.6, size * rng.range(0.15, 0.4), d * 0.6);
            let slide = (
                w * 0.15 * rng.range(-1.0, 1.0),
                d * 0.15 * rng.range(-1.0, 1.0),
            );
            block(&mut b, top, h, slide)?;
            0.5 * w.hypot(d)
        }
        PartKind::Pipe => {
            let pipe = size * rng.range(0.1, 0.2);
            let h = size * rng.range(0.5, 1.2);
            drum(&mut b, pipe * 1.6, h * 0.12, 0.0, 12)?;
            drum(&mut b, pipe, h, 0.0, 12)?;
            drum(&mut b, pipe * 1.3, h * 0.1, h * 0.7, 12)?;
            pipe * 1.6
        }
        PartKind::Vent => {
            let (w, d) = (size, size * 0.7);
            block(&mut b, DVec3::new(w, size * 0.1, d), 0.0, (0.0, 0.0))?;
            let slats = rng.int_range(3, 5);
            for i in 0..slats {
                let z = (i as f64 + 0.5) / slats as f64 - 0.5;
                let slat = DVec3::new(w * 0.85, size * 0.12, d * 0.07);
                block(&mut b, slat, size * 0.1, (0.0, z * d * 0.8))?;
            }
            0.5 * w.hypot(d)
        }
        PartKind::Antenna => {
            drum(&mut b, size * 0.15, size * 0.1, 0.0, 10)?;
            let mast = size * rng.range(1.0, 2.5);
            drum(&mut b, size * 0.03, mast, size * 0.1, 6)?;
            let tip = cone(size * 0.06, size * 0.2, 6)?;
            let at = DVec3::new(0.0, size * 0.1 + mast + size * 0.1, 0.0);
            b.push(&tip, DMat4::from_translation(at));
            size * 0.15
        }
    };
    Ok(Part {
        mesh: b.build()?,
        radius,
    })
}
