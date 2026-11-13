//! The shadows of the key light: the undo-able command that edits them.

use space3d_spacekit::ShadowParams;

use crate::command::Command;
use crate::scene::{Scene, SceneError};

impl Scene {
    /// The shadows the viewport casts (off in a new scene).
    pub fn shadows(&self) -> &ShadowParams {
        &self.shadows
    }
}

/// Replaces the shadows (one undo step, whatever changed in it).
#[derive(Debug, Clone)]
pub struct SetShadows {
    shadows: ShadowParams,
    previous: Option<ShadowParams>,
}

impl SetShadows {
    /// Sets the shadows to `shadows`; refused at apply time if a value is out of range.
    pub fn new(shadows: ShadowParams) -> Self {
        Self {
            shadows,
            previous: None,
        }
    }
}

impl Command for SetShadows {
    fn label_key(&self) -> &'static str {
        "scene.set_shadows"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        self.shadows
            .validate()
            .map_err(|e| SceneError::InvalidShadows(e.to_string()))?;
        self.previous = Some(std::mem::replace(&mut scene.shadows, self.shadows));
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        scene.shadows = self.previous.take().ok_or(SceneError::NotApplied)?;
        Ok(())
    }
}
