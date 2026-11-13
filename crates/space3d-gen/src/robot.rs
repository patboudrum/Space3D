//! "Robot": a humanoid, a mech or a drone assembled from a library of parts
//! (`robot_parts`): limbs, joints, heads, hands, thrusters.
//!
//! Ground at `y = 0`, centred on the origin, facing `+Z`, up is `+Y`. `height` is the overall
//! height (antennas excepted). Left/right symmetric unless `asymmetry` is raised. `limbs` counts
//! the mech's legs (2 biped … 6) and the drone's rotor arms (at least 3); the humanoid ignores
//! it. Faces carry a `Surface` label: eyes and thruster glow, cockpit and chest lights, nav
//! lights on the drone.

use crate::generator::{GenError, Generator};
use crate::params::{ParamDef, ParamKind, Params};
use crate::parts::MeshBuilder;
use crate::rng::GenRng;
use crate::robot_body::biped;
use crate::robot_drone::drone;
use crate::robot_parts::{HANDS, HEADS};
use crate::surface::Generated;

/// The built-in robot generator.
pub(crate) struct Robot;

const KINDS: &[&str] = &["humanoid", "mech", "drone"];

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
            default: "humanoid",
        },
    },
    ParamDef {
        id: "height",
        kind: ParamKind::Float {
            min: 1.0,
            max: 30.0,
            default: 4.0,
        },
    },
    ParamDef {
        id: "bulk",
        kind: ParamKind::Float {
            min: 0.0,
            max: 1.0,
            default: 0.5,
        },
    },
    ParamDef {
        id: "head",
        kind: ParamKind::Choice {
            options: HEADS,
            default: "visor",
        },
    },
    ParamDef {
        id: "hands",
        kind: ParamKind::Choice {
            options: HANDS,
            default: "fists",
        },
    },
    ParamDef {
        id: "limbs",
        kind: ParamKind::Int {
            min: 2,
            max: 8,
            default: 4,
        },
    },
    ParamDef {
        id: "armor",
        kind: unit(0.5),
    },
    ParamDef {
        id: "details",
        kind: unit(0.5),
    },
    ParamDef {
        id: "asymmetry",
        kind: unit(0.0),
    },
    ParamDef {
        id: "lights",
        kind: ParamKind::Bool { default: true },
    },
];

/// The parameters of a robot, read once from the validated [`Params`].
pub(crate) struct Spec<'a> {
    /// Overall height.
    pub height: f64,
    /// Thickness of body and limbs, `0..=1`.
    pub bulk: f64,
    pub head: &'a str,
    pub hands: &'a str,
    pub limbs: u32,
    /// Probability of each armour plate.
    pub armor: f64,
    /// Density of the extras (backpack, panels, antenna).
    pub details: f64,
    /// Chance that the right arm differs; size of its shoulder pad.
    pub asymmetry: f64,
    pub lights: bool,
}

impl Generator for Robot {
    fn id(&self) -> &'static str {
        "robot"
    }

    fn schema(&self) -> &'static [ParamDef] {
        SCHEMA
    }

    fn generate(&self, p: &Params, rng: &mut GenRng) -> Result<Generated, GenError> {
        let spec = Spec {
            height: p.float("height"),
            bulk: p.float("bulk"),
            head: p.choice("head"),
            hands: p.choice("hands"),
            limbs: p.int("limbs") as u32,
            armor: p.float("armor"),
            details: p.float("details"),
            asymmetry: p.float("asymmetry"),
            lights: p.bool("lights"),
        };
        let mut builder = MeshBuilder::new();
        match p.choice("kind") {
            "mech" => biped(&mut builder, &spec, rng, true)?,
            "drone" => drone(&mut builder, &spec, rng)?,
            _ => biped(&mut builder, &spec, rng, false)?,
        }
        Ok(builder.build_surfaces()?)
    }
}
