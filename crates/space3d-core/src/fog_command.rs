//! The fog: the undo-able command that edits it.

use space3d_spacekit::FogParams;

use crate::command::Command;
use crate::scene::{Scene, SceneError};

impl Scene {
    /// The fog drawn over the scene (off in a new scene).
    pub fn fog(&self) -> &FogParams {
        &self.fog
    }
}

/// Replaces the fog (one undo step, whatever changed in it).
#[derive(Debug, Clone)]
pub struct SetFog {
    fog: FogParams,
    previous: Option<FogParams>,
}

impl SetFog {
    /// Sets the fog to `fog`; refused at apply time if a value is out of range.
    pub fn new(fog: FogParams) -> Self {
        Self {
            fog,
            previous: None,
        }
    }
}

impl Command for SetFog {
    fn label_key(&self) -> &'static str {
        "scene.set_fog"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        self.fog
            .validate()
            .map_err(|e| SceneError::InvalidFog(e.to_string()))?;
        self.previous = Some(std::mem::replace(&mut scene.fog, self.fog));
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        scene.fog = self.previous.take().ok_or(SceneError::NotApplied)?;
        Ok(())
    }
}
