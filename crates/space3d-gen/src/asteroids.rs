//! The `asteroids` generator: the node of an asteroid field or belt in the scene.
//!
//! Its **mesh is a marker** (one small rock at the node's origin: something to select and move).
//! The rocks themselves are not part of the mesh: the viewport instances them from
//! [`asteroid_model`], like the buildings of a city (ADR-0023, ADR-0029). The parameters are the
//! schema below; [`field_params`] turns them into the layout parameters of `space3d-spacekit`.

use glam::{DMat4, DVec3};
use space3d_mesh::HalfEdgeMesh;
pub use space3d_spacekit::RockPlacement;
use space3d_spacekit::{FieldParams, FieldShape, RockGeometry, asteroid_layout, rock_geometry};

use crate::generator::{GenError, Generator};
use crate::params::{ParamDef, ParamKind, Params};
use crate::parts::MeshBuilder;
use crate::recipe::Recipe;
use crate::rng::GenRng;
use crate::surface::Generated;

/// Id of the asteroid generator (what a scene node's recipe names).
pub const ASTEROIDS_ID: &str = "asteroids";

/// The built-in asteroid-field generator.
pub(crate) struct Asteroids;

const SHAPES: &[&str] = &["belt", "cloud"];

const SCHEMA: &[ParamDef] = &[
    ParamDef {
        id: "shape",
        kind: ParamKind::Choice {
            options: SHAPES,
            default: "belt",
        },
    },
    ParamDef {
        id: "count",
        kind: ParamKind::Int {
            min: 1,
            max: 250_000,
            default: 5_000,
        },
    },
    ParamDef {
        id: "radius",
        kind: ParamKind::Float {
            min: 1.0,
            max: 20_000.0,
            default: 400.0,
        },
    },
    ParamDef {
        id: "inner",
        kind: ParamKind::Float {
            min: 0.0,
            max: 0.95,
            default: 0.6,
        },
    },
    ParamDef {
        id: "thickness",
        kind: ParamKind::Float {
            min: 0.0,
            max: 1.0,
            default: 0.15,
        },
    },
    ParamDef {
        id: "min_size",
        kind: ParamKind::Float {
            min: 0.005,
            max: 50.0,
            default: 0.4,
        },
    },
    ParamDef {
        id: "max_size",
        kind: ParamKind::Float {
            min: 0.005,
            max: 100.0,
            default: 4.0,
        },
    },
    ParamDef {
        id: "clumping",
        kind: ParamKind::Float {
            min: 0.0,
            max: 1.0,
            default: 0.5,
        },
    },
    ParamDef {
        id: "elongation",
        kind: ParamKind::Float {
            min: 0.0,
            max: 1.0,
            default: 0.35,
        },
    },
    ParamDef {
        id: "roughness",
        kind: ParamKind::Float {
            min: 0.0,
            max: 1.0,
            default: 0.6,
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
];

/// The layout parameters of a validated `asteroids` parameter set. The two sizes may come in
/// either order (a re-roll draws them independently): the smallest is the minimum.
pub fn field_params(p: &Params) -> FieldParams {
    let (a, b) = (p.float("min_size"), p.float("max_size"));
    FieldParams {
        shape: FieldShape::from_id(p.choice("shape")).unwrap_or(FieldShape::Belt),
        count: p.int("count") as u32,
        radius: p.float("radius"),
        inner: p.float("inner"),
        thickness: p.float("thickness"),
        min_size: a.min(b),
        max_size: a.max(b),
        clumping: p.float("clumping"),
        elongation: p.float("elongation"),
        variants: p.int("variants") as u32,
    }
}

/// Subdivision levels of the three levels of detail of a rock (most detailed first): 1 280, 320
/// and 80 triangles.
pub const ROCK_DETAILS: [u32; 3] = [3, 2, 1];

fn to_mesh(geometry: &RockGeometry) -> Result<HalfEdgeMesh, GenError> {
    let positions: Vec<DVec3> = geometry.positions.iter().map(|&p| DVec3::from(p)).collect();
    Ok(HalfEdgeMesh::from_polygons(
        &positions,
        &geometry.triangles,
    )?)
}

impl Generator for Asteroids {
    fn id(&self) -> &'static str {
        ASTEROIDS_ID
    }

    fn schema(&self) -> &'static [ParamDef] {
        SCHEMA
    }

    fn generate(&self, p: &Params, rng: &mut GenRng) -> Result<Generated, GenError> {
        let field = field_params(p);
        let rock = to_mesh(&rock_geometry(
            rng.next_u64(),
            p.float("roughness") as f32,
            1,
        ))?;
        // As big as the smallest rocks, so it hides among them.
        let size = DMat4::from_scale(DVec3::splat(field.min_size));
        let mut builder = MeshBuilder::new();
        builder.push(&rock, size);
        Ok(builder.build_surfaces()?)
    }
}

/// One rock model in its levels of detail.
#[derive(Debug, Clone)]
pub struct RockVariant {
    /// Most detailed first (see [`ROCK_DETAILS`]); the first contains the others.
    pub levels: Vec<HalfEdgeMesh>,
}

/// A field ready to be instanced.
#[derive(Debug, Clone)]
pub struct AsteroidModel {
    /// The layout parameters the recipe stands for.
    pub params: FieldParams,
    /// The rock models.
    pub variants: Vec<RockVariant>,
    /// Where the rocks go, relative to the node.
    pub placements: Vec<RockPlacement>,
}

/// Builds the rock models and the placements of an `asteroids` recipe.
pub fn asteroid_model(recipe: &Recipe) -> Result<AsteroidModel, GenError> {
    if recipe.generator != ASTEROIDS_ID {
        return Err(GenError::Recipe(format!(
            "`{}` is not an asteroid recipe",
            recipe.generator
        )));
    }
    let recipe = recipe.validated()?;
    let params = field_params(&recipe.params);
    let roughness = recipe.params.float("roughness") as f32;
    let placements =
        asteroid_layout(&params, recipe.seed).map_err(|e| GenError::Recipe(e.to_string()))?;
    let root = GenRng::new(recipe.seed);
    let variants = (0..params.variants)
        .map(|i| {
            let seed = root.fork("rock", u64::from(i)).seed();
            let levels = ROCK_DETAILS
                .iter()
                .map(|&detail| to_mesh(&rock_geometry(seed, roughness, detail)))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(RockVariant { levels })
        })
        .collect::<Result<Vec<_>, GenError>>()?;
    Ok(AsteroidModel {
        params,
        variants,
        placements,
    })
}
