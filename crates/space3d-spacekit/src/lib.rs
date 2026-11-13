//! Procedural space assets: planets, rings, nebulae, asteroids, stars.
//!
//! Headless and deterministic: the same parameters give the same sky on every OS. The GPU shader
//! (`shaders/sky.wgsl`) mirrors the noise of [`sky`] so the CPU can light a scene with the very
//! sky the viewport shows.

mod atmosphere;
mod planet;
mod sky;
mod world;

pub use atmosphere::{atmosphere_shell, cloud_density};
pub use planet::{PlanetError, PlanetKind, PlanetParams, PlanetSurface, planet_surface};
pub use sky::{WorldLight, lighting, nebula_color, value_noise};
pub use world::{WorldError, WorldParams};
