//! The [`Generator`] trait and the registry of built-in generators.

use space3d_mesh::MeshError;
use thiserror::Error;

use crate::asteroids::Asteroids;
use crate::building::Building;
use crate::city_generator::City;
use crate::debris::Debris;
use crate::params::{ParamDef, ParamError, Params};
use crate::pylon::Pylon;
use crate::rng::GenRng;
use crate::robot::Robot;
use crate::ship::Ship;
use crate::station::Station;
use crate::surface::{Generated, Surface};

/// Why a generation failed. Never a panic: the editor reports it and keeps the scene as it was.
#[derive(Debug, Error, Clone, PartialEq)]
pub enum GenError {
    /// No generator has this id (a project from a newer version, for instance).
    #[error("unknown generator `{0}`")]
    UnknownGenerator(String),
    /// The parameters do not fit the generator's schema.
    #[error("invalid parameters: {0}")]
    Params(#[from] ParamError),
    /// The generator produced (or was asked for) a mesh the kernel refuses.
    #[error("invalid mesh: {0}")]
    Mesh(#[from] MeshError),
    /// The recipe itself is inconsistent (e.g. it locks a parameter that does not exist).
    #[error("invalid recipe: {0}")]
    Recipe(String),
    /// A scatter was asked for something impossible (no face, bad numbers).
    #[error("invalid scatter: {0}")]
    Scatter(String),
    /// A scatter would create more parts than allowed.
    #[error("{count} parts requested, the maximum is {max}")]
    TooManyParts {
        /// Parts the request would create (estimate).
        count: usize,
        /// The limit.
        max: usize,
    },
}

/// A seeded, parametric model builder.
///
/// Contract: [`Generator::generate`] is a **pure function** of `(params, seed)` — same inputs,
/// same mesh, on every OS. It draws randomness only from the [`GenRng`] it is given (preferably
/// through [`GenRng::fork`]), never from the clock, thread RNGs or hash-map order.
pub trait Generator: Sync {
    /// Stable id (`snake_case`), stored in project files; also the stem of the i18n keys
    /// (`gen-<id>` for the name, `gen-<id>-<param>` for each parameter).
    fn id(&self) -> &'static str;

    /// The parameters, in display order.
    fn schema(&self) -> &'static [ParamDef];

    /// Builds the model. `params` is already normalised against [`Generator::schema`].
    fn generate(&self, params: &Params, rng: &mut GenRng) -> Result<Generated, GenError>;

    /// Surfaces the editor must have materials for even though no face of the generated mesh
    /// carries them (a city's mesh is its ground, its buildings are drawn separately).
    fn extra_surfaces(&self) -> &'static [Surface] {
        &[]
    }
}

static PYLON: Pylon = Pylon;
static SHIP: Ship = Ship;
static BUILDING: Building = Building;
static CITY: City = City;
static ROBOT: Robot = Robot;
static ASTEROIDS: Asteroids = Asteroids;
static STATION: Station = Station;
static DEBRIS: Debris = Debris;

/// Every built-in generator, in menu order.
pub fn generators() -> &'static [&'static dyn Generator] {
    static ALL: [&dyn Generator; 8] = [
        &PYLON, &SHIP, &BUILDING, &CITY, &ROBOT, &ASTEROIDS, &STATION, &DEBRIS,
    ];
    &ALL
}

/// The generator called `id`.
pub fn find(id: &str) -> Option<&'static dyn Generator> {
    generators().iter().copied().find(|g| g.id() == id)
}
