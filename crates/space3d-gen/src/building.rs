//! "Building": towers, arches, bridges and modular blocks — the megastructure generator.
//!
//! Ground at `y = 0`, centred on the origin, up is `+Y`. One schema serves the four kinds;
//! `modules` counts the repeated unit (tiers, arches, spans, blocks per side). Faces carry a
//! `Surface` label: lit windows, trim bands and beacons turn into materials in the editor.

use crate::building_span::{arch, bridge};
use crate::building_tower::{blocks, tower};
use crate::generator::{GenError, Generator};
use crate::params::{ParamDef, ParamKind, Params};
use crate::parts::MeshBuilder;
use crate::rng::GenRng;
use crate::surface::Generated;

/// The built-in building generator.
pub(crate) struct Building;

const KINDS: &[&str] = &["tower", "arch", "bridge", "blocks"];

const SCHEMA: &[ParamDef] = &[
    ParamDef {
        id: "kind",
        kind: ParamKind::Choice {
            options: KINDS,
            default: "tower",
        },
    },
    ParamDef {
        id: "width",
        kind: ParamKind::Float {
            min: 4.0,
            max: 40.0,
            default: 10.0,
        },
    },
    ParamDef {
        id: "height",
        kind: ParamKind::Float {
            min: 6.0,
            max: 120.0,
            default: 30.0,
        },
    },
    ParamDef {
        id: "modules",
        kind: ParamKind::Int {
            min: 1,
            max: 8,
            default: 4,
        },
    },
    ParamDef {
        id: "taper",
        kind: ParamKind::Float {
            min: 0.0,
            max: 0.5,
            default: 0.12,
        },
    },
    ParamDef {
        id: "irregularity",
        kind: ParamKind::Float {
            min: 0.0,
            max: 1.0,
            default: 0.3,
        },
    },
    ParamDef {
        id: "bands",
        kind: ParamKind::Float {
            min: 0.0,
            max: 1.0,
            default: 0.5,
        },
    },
    ParamDef {
        id: "windows",
        kind: ParamKind::Float {
            min: 0.0,
            max: 1.0,
            default: 0.5,
        },
    },
    ParamDef {
        id: "beacons",
        kind: ParamKind::Bool { default: true },
    },
];

/// The parameters of a building, read once from the validated [`Params`].
pub(crate) struct Spec {
    /// Footprint: tower base, arch clear span, bridge span, block size.
    pub width: f64,
    /// Overall height (a bridge's deck height, a block's tallest roof).
    pub height: f64,
    /// Repeated units: tiers, arches, spans, blocks per side.
    pub modules: u64,
    pub taper: f64,
    pub irregularity: f64,
    /// Probability of each trim band / rail / sky bridge.
    pub bands: f64,
    /// Probability that a window cell is lit.
    pub windows: f64,
    pub beacons: bool,
}

impl Generator for Building {
    fn id(&self) -> &'static str {
        "building"
    }

    fn schema(&self) -> &'static [ParamDef] {
        SCHEMA
    }

    fn generate(&self, p: &Params, rng: &mut GenRng) -> Result<Generated, GenError> {
        let spec = Spec {
            width: p.float("width"),
            height: p.float("height"),
            modules: p.int("modules") as u64,
            taper: p.float("taper"),
            irregularity: p.float("irregularity"),
            bands: p.float("bands"),
            windows: p.float("windows"),
            beacons: p.bool("beacons"),
        };
        let mut builder = MeshBuilder::new();
        match p.choice("kind") {
            "arch" => arch(&mut builder, &spec, rng)?,
            "bridge" => bridge(&mut builder, &spec, rng)?,
            "blocks" => blocks(&mut builder, &spec, rng)?,
            _ => tower(&mut builder, &spec, rng)?,
        }
        Ok(builder.build_surfaces()?)
    }
}
