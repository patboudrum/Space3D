//! "Pylon": a stack of tapering tiers with optional fins and a spire. The framework's reference
//! generator — small, but it uses every kind of parameter and one random sub-stream per tier.

use glam::{DMat4, DQuat, DVec3};
use space3d_mesh::primitives::{cone, cuboid, cylinder};

use crate::generator::{GenError, Generator};
use crate::params::{ParamDef, ParamKind, Params};
use crate::parts::MeshBuilder;
use crate::rng::GenRng;
use crate::surface::Generated;

/// The built-in pylon generator.
pub(crate) struct Pylon;

const SHAPES: &[&str] = &["box", "round", "mixed"];

const SCHEMA: &[ParamDef] = &[
    ParamDef {
        id: "tiers",
        kind: ParamKind::Int {
            min: 1,
            max: 12,
            default: 5,
        },
    },
    ParamDef {
        id: "base_width",
        kind: ParamKind::Float {
            min: 1.0,
            max: 8.0,
            default: 3.0,
        },
    },
    ParamDef {
        id: "tier_height",
        kind: ParamKind::Float {
            min: 0.5,
            max: 4.0,
            default: 1.5,
        },
    },
    ParamDef {
        id: "taper",
        kind: ParamKind::Float {
            min: 0.0,
            max: 0.4,
            default: 0.15,
        },
    },
    ParamDef {
        id: "twist",
        kind: ParamKind::Float {
            min: 0.0,
            max: 90.0,
            default: 0.0,
        },
    },
    ParamDef {
        id: "shape",
        kind: ParamKind::Choice {
            options: SHAPES,
            default: "box",
        },
    },
    ParamDef {
        id: "fins",
        kind: ParamKind::Bool { default: true },
    },
];

impl Generator for Pylon {
    fn id(&self) -> &'static str {
        "pylon"
    }

    fn schema(&self) -> &'static [ParamDef] {
        SCHEMA
    }

    fn generate(&self, p: &Params, rng: &mut GenRng) -> Result<Generated, GenError> {
        let (tiers, height) = (p.int("tiers") as u64, p.float("tier_height"));
        let (taper, twist) = (p.float("taper"), p.float("twist").to_radians());
        let mut width = p.float("base_width");
        let mut builder = MeshBuilder::new();
        let mut y = 0.0;
        for i in 0..tiers {
            // One sub-stream per tier: tier 3 looks the same whatever the tier count.
            let mut r = rng.fork("tier", i);
            let h = height * r.range(0.75, 1.25);
            let round = match p.choice("shape") {
                "round" => true,
                "mixed" => r.chance(0.5),
                _ => false,
            };
            let turn = DQuat::from_rotation_y(twist * i as f64);
            let at = |dx: f64, dy: f64, dz: f64| {
                DMat4::from_rotation_translation(
                    turn,
                    DVec3::new(0.0, y + dy, 0.0) + turn * DVec3::new(dx, 0.0, dz),
                )
            };
            let body = if round {
                cylinder(width * 0.5, h, 16)?
            } else {
                cuboid(DVec3::new(width, h, width))?
            };
            builder.push(&body, at(0.0, h * 0.5, 0.0));
            if p.bool("fins") {
                let fin = width * 0.1;
                let fin_h = h * r.range(0.4, 1.0);
                let fin_mesh = cuboid(DVec3::new(fin, fin_h, fin))?;
                let reach = (width + fin) * 0.5;
                for (dx, dz) in [(reach, 0.0), (-reach, 0.0), (0.0, reach), (0.0, -reach)] {
                    builder.push(&fin_mesh, at(dx, fin_h * 0.5, dz));
                }
            }
            y += h;
            width *= 1.0 - taper;
        }
        let mut r = rng.fork("spire", 0);
        let spire_h = height * r.range(0.8, 2.0);
        builder.push(
            &cone(width * 0.3, spire_h, 8)?,
            DMat4::from_translation(DVec3::new(0.0, y + spire_h * 0.5, 0.0)),
        );
        Ok(builder.build()?.into())
    }
}
