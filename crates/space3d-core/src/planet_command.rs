//! The undo-able command that edits a planet.

use space3d_spacekit::PlanetParams;

use crate::command::Command;
use crate::scene::{NodeId, Scene, SceneError};

/// Replaces the parameters of a planet node (one undo step, whatever changed in them).
///
/// Refused, leaving the scene untouched, if the node is missing, is not a planet, or a value is
/// out of range.
#[derive(Debug, Clone)]
pub struct SetPlanet {
    id: NodeId,
    planet: PlanetParams,
    previous: Option<PlanetParams>,
}

impl SetPlanet {
    /// Makes `planet` the look of node `id`.
    pub fn new(id: NodeId, planet: PlanetParams) -> Self {
        Self {
            id,
            planet,
            previous: None,
        }
    }
}

impl Command for SetPlanet {
    fn label_key(&self) -> &'static str {
        "scene.set_planet"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        self.planet
            .validate()
            .map_err(|e| SceneError::InvalidPlanet(e.to_string()))?;
        let node = scene.node_mut(self.id)?;
        let old = node.planet.replace(self.planet);
        if old.is_none() {
            node.planet = None;
            return Err(SceneError::NotAPlanet(self.id));
        }
        self.previous = old;
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let old = self.previous.take().ok_or(SceneError::NotApplied)?;
        scene.node_mut(self.id)?.planet = Some(old);
        Ok(())
    }
}
