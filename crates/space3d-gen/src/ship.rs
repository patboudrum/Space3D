//! "Ship": a blockout of a spacecraft — a lofted hull plus wings, engines and a bridge.
//!
//! Nose towards `+Z`, up is `+Y`, centred on the hull's length. The ship is left/right
//! symmetric by construction (see `ship_hull` and `ship_parts`). Details, panels and lights
//! come in P3.4.

use space3d_mesh::HalfEdgeMesh;

use crate::generator::{GenError, Generator};
use crate::params::{ParamDef, ParamKind, Params};
use crate::parts::MeshBuilder;
use crate::rng::GenRng;
use crate::ship_hull::{HULLS, Hull, HullParams};
use crate::ship_parts::{WINGS, bridge, engines, wings};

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
];

impl Generator for Ship {
    fn id(&self) -> &'static str {
        "ship"
    }

    fn schema(&self) -> &'static [ParamDef] {
        SCHEMA
    }

    fn generate(&self, p: &Params, rng: &mut GenRng) -> Result<HalfEdgeMesh, GenError> {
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
        wings(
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
        Ok(builder.build()?)
    }
}
