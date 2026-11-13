//! Storage of the world (starfield and nebula) of a scene (format version 7).

use serde::{Deserialize, Serialize};
use space3d_spacekit::WorldParams;

use super::ProjectError;

/// The world as written in the file. Every field has a default, so a file written before a
/// setting existed still loads (with the default value).
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub(super) struct WorldDoc {
    seed: u64,
    star_density: f32,
    star_brightness: f32,
    nebula_amount: f32,
    nebula_scale: f32,
    nebula_glow: f32,
    palette: [[f32; 3]; 3],
    light_intensity: f32,
}

impl Default for WorldDoc {
    fn default() -> Self {
        Self::from_world(&WorldParams::default())
    }
}

impl WorldDoc {
    pub(super) fn from_world(w: &WorldParams) -> Self {
        Self {
            seed: w.seed,
            star_density: w.star_density,
            star_brightness: w.star_brightness,
            nebula_amount: w.nebula_amount,
            nebula_scale: w.nebula_scale,
            nebula_glow: w.nebula_glow,
            palette: w.palette,
            light_intensity: w.light_intensity,
        }
    }

    /// The parameters, refused if a value is out of range (a hand-edited file).
    pub(super) fn to_world(&self) -> Result<WorldParams, ProjectError> {
        let world = WorldParams {
            seed: self.seed,
            star_density: self.star_density,
            star_brightness: self.star_brightness,
            nebula_amount: self.nebula_amount,
            nebula_scale: self.nebula_scale,
            nebula_glow: self.nebula_glow,
            palette: self.palette,
            light_intensity: self.light_intensity,
        };
        world
            .validate()
            .map_err(|e| ProjectError::Invalid(e.to_string()))?;
        Ok(world)
    }
}
