//! The world of a scene (its starfield and nebula) and the undo-able command that edits it.

use space3d_spacekit::WorldParams;

use crate::command::Command;
use crate::scene::{Scene, SceneError};

impl Scene {
    /// The sky around the scene. It is drawn behind the objects and lights them.
    pub fn world(&self) -> &WorldParams {
        &self.world
    }
}

/// Replaces the world parameters (one undo step, whatever changed in them).
#[derive(Debug, Clone)]
pub struct SetWorld {
    world: WorldParams,
    previous: Option<WorldParams>,
}

impl SetWorld {
    /// Sets the world to `world`; refused at apply time if a value is out of range.
    pub fn new(world: WorldParams) -> Self {
        Self {
            world,
            previous: None,
        }
    }
}

impl Command for SetWorld {
    fn label_key(&self) -> &'static str {
        "scene.set_world"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        self.world
            .validate()
            .map_err(|e| SceneError::InvalidWorld(e.to_string()))?;
        self.previous = Some(std::mem::replace(&mut scene.world, self.world));
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        scene.world = self.previous.take().ok_or(SceneError::NotApplied)?;
        Ok(())
    }
}
