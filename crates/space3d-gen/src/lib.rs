//! Seeded parametric generators: framework, greebles, ships, buildings, cities, robots.
//!
//! The framework (P3.1): a [`Generator`] declares a typed parameter schema ([`ParamDef`]) and
//! builds a [`HalfEdgeMesh`](space3d_mesh::HalfEdgeMesh) from `(parameters, seed)` as a pure
//! function. A [`Recipe`] bundles the generator id, seed, parameters and the re-roll locks; the
//! editor stores it on the scene node and builds its parameter panel from the schema.
//!
//! Greebles (P3.2): [`scatter`] adds kitbash parts ([`GreebleStyle`]) on chosen faces of a mesh.
//!
//! Ship v1 (P3.3): the `ship` generator, a lofted hull with wings, engines and a bridge, symmetric
//! left/right.
//!
//! Ship v2 (P3.4): panels, windows, antennas, navigation lights and engine glow; faces carry a
//! [`Surface`] label the editor turns into materials.
//!
//! Ship style presets (P3.5): [`presets_for`] and [`Recipe::with_preset`] switch the ship to a
//! named look (military, cargo, sleek, alien) by setting its parameters.
//!
//! Buildings (P3.6): the `building` generator — towers, arches, bridges and modular blocks, with
//! lit windows, trim bands and beacons labelled as [`Surface`]s.
//!
//! City layout (P3.7): [`city_layout`] places thousands of buildings as [`Placement`]s (position,
//! turn, scale, prototype index) for GPU instancing.
//!
//! City node (P3.7b): the `city` generator (its mesh is the ground) and [`city_model`], which
//! builds the building prototypes and placements a viewport instances.
//!
//! Robots (P3.8): the `robot` generator — humanoid, mech and drone assembled from a part library
//! (limbs, heads, hands, thrusters), with glowing eyes, cockpit and navigation lights.
//!
//! Asteroid fields (P4.5): the `asteroids` generator (its mesh is a marker) and [`asteroid_model`],
//! which builds the rock models and placements a viewport instances.
//!
//! Stations (P4.7 extra): the `station` generator — a spinning wheel, a truss with modules or a
//! hub with docking arms, with lit windows, glowing docking mouths and a beacon.
//!
//! Debris (P4.7 extra): the `debris` generator — a cloud of scrap, a broken ship or a dead
//! satellite, with lit cockpit windows, red emergency lights and an antenna beacon.
//!
//! Headless and deterministic (CLAUDE.md): randomness comes only from [`GenRng`].

mod asteroids;
mod building;
mod building_facade;
mod building_span;
mod building_tower;
mod city;
mod city_generator;
mod city_model;
mod debris;
mod debris_kinds;
mod debris_parts;
mod generator;
mod greeble_parts;
mod params;
mod parts;
mod preset;
mod pylon;
mod recipe;
mod rng;
mod robot;
mod robot_body;
mod robot_drone;
mod robot_parts;
mod scatter;
mod ship;
mod ship_details;
mod ship_hull;
mod ship_modules;
mod ship_parts;
mod station;
mod station_kinds;
mod station_parts;
mod surface;

pub use asteroids::{
    ASTEROIDS_ID, AsteroidModel, ROCK_DETAILS, RockPlacement, RockVariant, asteroid_model,
    field_params,
};
pub use city::{CityParams, MAX_PLACEMENTS, Placement, city_layout};
pub use city_generator::CITY_ID;
pub use city_model::{CityModel, CityVariant, city_model};
pub use generator::{GenError, Generator, find, generators};
pub use greeble_parts::GreebleStyle;
pub use params::{ParamDef, ParamError, ParamKind, ParamValue, Params};
pub use parts::MeshBuilder;
pub use preset::{Preset, presets, presets_for};
pub use recipe::Recipe;
pub use rng::GenRng;
pub use scatter::{MAX_PARTS, ScatterParams, Scattered, scatter};
pub use surface::{Generated, Surface};
