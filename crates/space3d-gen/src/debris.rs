//! "Debris": space wreckage — a cloud of scrap, a broken ship or a dead satellite
//! (`debris_kinds`).
//!
//! Centred on the origin, no preferred "up". `size` is the overall extent: every kind stays
//! within `±size / 2` on every axis. The seed moves and turns the fragments. Faces carry a
//! `Surface` label: lit cockpit windows, dim engine glow, red emergency lights, an antenna beacon.

use crate::debris_kinds::{satellite, scrap, wreck};
use crate::generator::{GenError, Generator};
use crate::params::{ParamDef, ParamKind, Params};
use crate::parts::MeshBuilder;
use crate::rng::GenRng;
use crate::surface::Generated;

/// The built-in debris generator.
pub(crate) struct Debris;

const KINDS: &[&str] = &["scrap", "wreck", "satellite"];

const SCHEMA: &[ParamDef] = &[
    ParamDef {
        id: "kind",
        kind: ParamKind::Choice {
            options: KINDS,
            default: "scrap",
        },
    },
    ParamDef {
        id: "size",
        kind: ParamKind::Float {
            min: 1.0,
            max: 2000.0,
            default: 40.0,
        },
    },
    ParamDef {
        id: "pieces",
        kind: ParamKind::Int {
            min: 0,
            max: 80,
            default: 16,
        },
    },
    ParamDef {
        id: "damage",
        kind: ParamKind::Float {
            min: 0.0,
            max: 1.0,
            default: 0.5,
        },
    },
    ParamDef {
        id: "lights",
        kind: ParamKind::Bool { default: true },
    },
];

/// The parameters of a piece of debris, read once from the validated [`Params`].
pub(crate) struct Spec {
    /// Overall extent.
    pub size: f64,
    /// Loose fragments (a cloud of scrap always has at least one).
    pub pieces: u32,
    /// `0` intact … `1` shredded: spread of the fragments, torn plates, bent arrays.
    pub damage: f64,
    /// Emergency lights and the antenna beacon.
    pub lights: bool,
}

impl Generator for Debris {
    fn id(&self) -> &'static str {
        "debris"
    }

    fn schema(&self) -> &'static [ParamDef] {
        SCHEMA
    }

    fn generate(&self, p: &Params, rng: &mut GenRng) -> Result<Generated, GenError> {
        let spec = Spec {
            size: p.float("size"),
            pieces: p.int("pieces") as u32,
            damage: p.float("damage"),
            lights: p.bool("lights"),
        };
        let mut builder = MeshBuilder::new();
        match p.choice("kind") {
            "wreck" => wreck(&mut builder, &spec, rng)?,
            "satellite" => satellite(&mut builder, &spec, rng)?,
            _ => scrap(&mut builder, &spec, rng)?,
        }
        Ok(builder.build_surfaces()?)
    }
}
