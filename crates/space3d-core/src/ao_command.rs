//! The ambient occlusion of the viewport: the undo-able command that edits it.

use space3d_spacekit::AoParams;

use crate::command::Command;
use crate::scene::{Scene, SceneError};

impl Scene {
    /// The ambient occlusion the viewport draws (off in a new scene).
    pub fn ao(&self) -> &AoParams {
        &self.ao
    }
}

/// Replaces the ambient occlusion (one undo step, whatever changed in it).
#[derive(Debug, Clone)]
pub struct SetAo {
    ao: AoParams,
    previous: Option<AoParams>,
}

impl SetAo {
    /// Sets the occlusion to `ao`; refused at apply time if a value is out of range.
    pub fn new(ao: AoParams) -> Self {
        Self { ao, previous: None }
    }
}

impl Command for SetAo {
    fn label_key(&self) -> &'static str {
        "scene.set_ao"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        self.ao
            .validate()
            .map_err(|e| SceneError::InvalidAo(e.to_string()))?;
        self.previous = Some(std::mem::replace(&mut scene.ao, self.ao));
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        scene.ao = self.previous.take().ok_or(SceneError::NotApplied)?;
        Ok(())
    }
}
