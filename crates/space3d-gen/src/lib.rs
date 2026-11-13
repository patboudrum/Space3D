//! Seeded parametric generators: framework, greebles, ships, buildings, cities, robots.
//!
//! The framework (P3.1): a [`Generator`] declares a typed parameter schema ([`ParamDef`]) and
//! builds a [`HalfEdgeMesh`](space3d_mesh::HalfEdgeMesh) from `(parameters, seed)` as a pure
//! function. A [`Recipe`] bundles the generator id, seed, parameters and the re-roll locks; the
//! editor stores it on the scene node and builds its parameter panel from the schema.
//!
//! Headless and deterministic (CLAUDE.md): randomness comes only from [`GenRng`].

mod generator;
mod params;
mod parts;
mod pylon;
mod recipe;
mod rng;

pub use generator::{GenError, Generator, find, generators};
pub use params::{ParamDef, ParamError, ParamKind, ParamValue, Params};
pub use parts::MeshBuilder;
pub use recipe::Recipe;
pub use rng::GenRng;
