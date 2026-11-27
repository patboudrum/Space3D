//! "Ship": a blockout of a spacecraft — a lofted hull plus wings, engines and a bridge.
//!
//! Nose towards `+Z`, up is `+Y`, centred on the hull's length. The ship is left/right
//! symmetric by construction (see `ship_hull` and `ship_parts`). `ship_details` adds panels,
//! windows, antennas and navigation lights; faces carry a `Surface` label for the materials.

use glam::DVec3;

use crate::generator::{GenError, Generator};
use crate::params::{ParamDef, ParamKind, Params};
use crate::parts::MeshBuilder;
use crate::rng::GenRng;
use crate::ship_details::{antennas, nav_lights, panels, windows};
use crate::ship_hull::{HULLS, Hull, HullParams};
use crate::ship_modules::{collars, hatches, legs, pods};
use crate::ship_parts::{WINGS, bridge, engines, wings};
use crate::surface::Generated;

/// The built-in ship generator.
pub(crate) struct Ship;

const SCHEMA: &[ParamDef] = &[
    ParamDef {
        id: "hull",
        kind: ParamKind::Choice {
            options: HULLS,
            default: "dart",
        },
    },
    ParamDef {
        id: "length",
        kind: ParamKind::Float {
            min: 4.0,
            max: 40.0,
            default: 12.0,
        },
    },
    ParamDef {
        id: "beam",
        kind: ParamKind::Float {
            min: 0.12,
            max: 0.6,
            default: 0.3,
        },
    },
    ParamDef {
        id: "depth",
        kind: ParamKind::Float {
            min: 0.2,
            max: 0.9,
            default: 0.45,
        },
    },
    ParamDef {
        id: "sections",
        kind: ParamKind::Int {
            min: 4,
            max: 12,
            default: 7,
        },
    },
    ParamDef {
        id: "chamfer",
        kind: ParamKind::Float {
            min: 0.0,
            max: 0.8,
            default: 0.35,
        },
    },
    ParamDef {
        id: "bluntness",
        kind: ParamKind::Float {
            min: 0.0,
            max: 1.0,
            default: 0.2,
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
        id: "wings",
        kind: ParamKind::Choice {
            options: WINGS,
            default: "swept",
        },
    },
    ParamDef {
        id: "wing_span",
        kind: ParamKind::Float {
            min: 0.1,
            max: 1.0,
            default: 0.5,
        },
    },
    ParamDef {
        id: "engines",
        kind: ParamKind::Int {
            min: 1,
            max: 6,
            default: 2,
        },
    },
    ParamDef {
        id: "engine_size",
        kind: ParamKind::Float {
            min: 0.3,
            max: 1.0,
            default: 0.7,
        },
    },
    ParamDef {
        id: "bridge",
        kind: ParamKind::Bool { default: true },
    },
    ParamDef {
        id: "panels",
        kind: ParamKind::Float {
            min: 0.0,
            max: 1.0,
            default: 0.6,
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
        id: "antennas",
        kind: ParamKind::Int {
            min: 0,
            max: 4,
            default: 1,
        },
    },
    ParamDef {
        id: "lights",
        kind: ParamKind::Bool { default: true },
    },
    ParamDef {
        id: "modules",
        kind: ParamKind::Int {
            min: 0,
            max: 8,
            default: 0,
        },
    },
    ParamDef {
        id: "greebles",
        kind: ParamKind::Float {
            min: 0.0,
            max: 1.0,
            default: 0.0,
        },
    },
    ParamDef {
        id: "legs",
        kind: ParamKind::Int {
            min: 0,
            max: 4,
            default: 0,
        },
    },
    ParamDef {
        id: "pods",
        kind: ParamKind::Int {
            min: 0,
            max: 2,
            default: 0,
        },
    },
];

impl Generator for Ship {
    fn id(&self) -> &'static str {
        "ship"
    }

    fn schema(&self) -> &'static [ParamDef] {
        SCHEMA
    }

    fn generate(&self, p: &Params, rng: &mut GenRng) -> Result<Generated, GenError> {
        let hull = Hull::new(
            &HullParams {
                kind: p.choice("hull"),
                length: p.float("length"),
                beam: p.float("beam"),
                depth: p.float("depth"),
                sections: p.int("sections") as u64,
                chamfer: p.float("chamfer"),
                bluntness: p.float("bluntness"),
                irregularity: p.float("irregularity"),
            },
            rng,
        );
        let mut builder = MeshBuilder::new();
        builder.push(&hull.mesh()?, glam::DMat4::IDENTITY);
        let wing_tip = wings(
            &mut builder,
            &hull,
            p.choice("wings"),
            p.float("wing_span"),
            rng,
        )?;
        engines(
            &mut builder,
            &hull,
            p.int("engines") as u64,
            p.float("engine_size"),
            rng,
        )?;
        if p.bool("bridge") {
            bridge(&mut builder, &hull, rng)?;
        }
        collars(&mut builder, &hull, p.int("modules") as u64, rng)?;
        pods(&mut builder, &hull, p.int("pods") as u64, rng)?;
        legs(&mut builder, &hull, p.int("legs") as u64, rng)?;
        panels(&mut builder, &hull, p.float("panels"), rng)?;
        hatches(&mut builder, &hull, p.float("greebles"), rng)?;
        windows(&mut builder, &hull, p.float("windows"), rng)?;
        antennas(&mut builder, &hull, p.int("antennas") as u64, rng)?;
        if p.bool("lights") {
            // On the wing tip, else on the flank at the widest point.
            let at = wing_tip.unwrap_or_else(|| {
                let s = hull.at(0.5);
                DVec3::new(s.hw, (s.top + s.bottom) * 0.5, s.z)
            });
            nav_lights(&mut builder, &hull, at)?;
        }
        Ok(builder.build_surfaces()?)
    }
}
