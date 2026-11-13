//! The `city` generator: the node of a city in the scene.
//!
//! Its **mesh is the ground** (one slab under the whole city: something to select, move and
//! click on, a few bytes whatever the size). The buildings are not part of the mesh: the viewport
//! instances them from [`city_model`](crate::city_model), see ADR-0023. The parameters are the
//! schema below; [`CityParams::from_params`] turns them into the layout parameters.

use glam::{DMat4, DVec3};
use space3d_mesh::primitives::cuboid;

use crate::city::CityParams;
use crate::generator::{GenError, Generator};
use crate::params::{ParamDef, ParamKind, Params};
use crate::parts::MeshBuilder;
use crate::rng::GenRng;
use crate::surface::{Generated, Surface};

/// Id of the city generator (what a scene node's recipe names).
pub const CITY_ID: &str = "city";

/// The built-in city generator.
pub(crate) struct City;

const SCHEMA: &[ParamDef] = &[
    ParamDef {
        id: "blocks",
        // 250 x 250 blocks of 4 x 4 lots is exactly the 1 000 000-lot guard.
        kind: ParamKind::Int {
            min: 1,
            max: 250,
            default: 40,
        },
    },
    ParamDef {
        id: "lots",
        kind: ParamKind::Int {
            min: 1,
            max: 4,
            default: 2,
        },
    },
    ParamDef {
        id: "variants",
        kind: ParamKind::Int {
            min: 1,
            max: 16,
            default: 6,
        },
    },
    ParamDef {
        id: "lot_size",
        kind: ParamKind::Float {
            min: 6.0,
            max: 40.0,
            default: 14.0,
        },
    },
    ParamDef {
        id: "street_width",
        kind: ParamKind::Float {
            min: 0.0,
            max: 30.0,
            default: 10.0,
        },
    },
    ParamDef {
        id: "min_height",
        kind: ParamKind::Float {
            min: 6.0,
            max: 300.0,
            default: 10.0,
        },
    },
    ParamDef {
        id: "max_height",
        kind: ParamKind::Float {
            min: 6.0,
            max: 300.0,
            default: 140.0,
        },
    },
    ParamDef {
        id: "vacancy",
        kind: ParamKind::Float {
            min: 0.0,
            max: 0.5,
            default: 0.05,
        },
    },
];

impl CityParams {
    /// The layout parameters of a validated `city` parameter set. The two heights may come in
    /// either order (a re-roll draws them independently): the lowest is the minimum.
    pub fn from_params(p: &Params) -> Self {
        let (a, b) = (p.float("min_height"), p.float("max_height"));
        let lot_size = p.float("lot_size");
        Self {
            blocks: p.int("blocks") as u32,
            lots: p.int("lots") as u32,
            variants: p.int("variants") as u32,
            lot_size,
            street_width: p.float("street_width"),
            // A building fills most of its lot; the building generator accepts 4..=40.
            prototype_width: (lot_size * 0.76).clamp(4.0, 40.0),
            prototype_height: 30.0,
            min_height: a.min(b),
            max_height: a.max(b),
            vacancy: p.float("vacancy"),
        }
    }
}

/// Thickness of the ground slab and how far its top sits under the building bases.
const SLAB: f64 = 1.0;
const SINK: f64 = 0.05;

impl Generator for City {
    fn id(&self) -> &'static str {
        CITY_ID
    }

    fn schema(&self) -> &'static [ParamDef] {
        SCHEMA
    }

    fn generate(&self, p: &Params, _rng: &mut GenRng) -> Result<Generated, GenError> {
        let city = CityParams::from_params(p);
        city.check()?;
        let side = city.extent() + city.street_width;
        let slab = cuboid(DVec3::new(side, SLAB, side))?;
        let mut builder = MeshBuilder::new();
        let down = DMat4::from_translation(DVec3::new(0.0, -SINK - SLAB * 0.5, 0.0));
        // Streets and pavement: the dark "trim" look; the buildings use the rest.
        builder.push_as(&slab, down, Surface::Trim);
        Ok(builder.build_surfaces()?)
    }

    fn extra_surfaces(&self) -> &'static [Surface] {
        &[
            Surface::Hull,
            Surface::Trim,
            Surface::Window,
            Surface::Beacon,
        ]
    }
}
