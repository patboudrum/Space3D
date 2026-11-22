//! "Station": a space station — a spinning wheel, a long truss with modules, or a hub with
//! docking arms (`station_kinds`).
//!
//! Centred on the origin; the wheel and the hub turn around `Y`, the truss lies along `X`.
//! `size` is the overall diameter (length for the truss); every kind stays within `±size / 2`
//! horizontally. The seed varies the size and spacing of the modules. Faces carry a
//! `Surface` label: lit windows, glowing docking mouths, a beacon on top, navigation lights.

use crate::generator::{GenError, Generator};
use crate::params::{ParamDef, ParamKind, Params};
use crate::parts::MeshBuilder;
use crate::rng::GenRng;
use crate::station_kinds::{hub, spine, wheel};
use crate::surface::Generated;

/// The built-in station generator.
pub(crate) struct Station;

const KINDS: &[&str] = &["wheel", "spine", "hub"];

const fn unit(default: f64) -> ParamKind {
    ParamKind::Float {
        min: 0.0,
        max: 1.0,
        default,
    }
}

const SCHEMA: &[ParamDef] = &[
    ParamDef {
        id: "kind",
        kind: ParamKind::Choice {
            options: KINDS,
            default: "wheel",
        },
    },
    ParamDef {
        id: "size",
        kind: ParamKind::Float {
            min: 20.0,
            max: 2000.0,
            default: 200.0,
        },
    },
    ParamDef {
        id: "modules",
        kind: ParamKind::Int {
            min: 0,
            max: 16,
            default: 6,
        },
    },
    ParamDef {
        id: "arms",
        kind: ParamKind::Int {
            min: 3,
            max: 8,
            default: 4,
        },
    },
    ParamDef {
        id: "panels",
        kind: unit(0.5),
    },
    ParamDef {
        id: "details",
        kind: unit(0.5),
    },
    ParamDef {
        id: "lights",
        kind: ParamKind::Bool { default: true },
    },
];

/// The parameters of a station, read once from the validated [`Params`].
pub(crate) struct Spec {
    /// Overall diameter (length for the truss).
    pub size: f64,
    /// Habitat modules (on the ring, the truss, or the arms).
    pub modules: u32,
    /// Spokes of the wheel, docking arms of the hub.
    pub arms: u32,
    /// Size of the solar arrays, `0` for none.
    pub panels: f64,
    /// Density of windows, radiators and masts.
    pub details: f64,
    pub lights: bool,
}

impl Generator for Station {
    fn id(&self) -> &'static str {
        "station"
    }

    fn schema(&self) -> &'static [ParamDef] {
        SCHEMA
    }

    fn generate(&self, p: &Params, rng: &mut GenRng) -> Result<Generated, GenError> {
        let spec = Spec {
            size: p.float("size"),
            modules: p.int("modules") as u32,
            arms: p.int("arms") as u32,
            panels: p.float("panels"),
            details: p.float("details"),
            lights: p.bool("lights"),
        };
        let mut builder = MeshBuilder::new();
        match p.choice("kind") {
            "spine" => spine(&mut builder, &spec, rng)?,
            "hub" => hub(&mut builder, &spec, rng)?,
            _ => wheel(&mut builder, &spec, rng)?,
        }
        Ok(builder.build_surfaces()?)
    }
}
