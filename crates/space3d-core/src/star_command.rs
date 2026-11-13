//! The undo-able command that edits a star.

use space3d_spacekit::StarParams;

use crate::command::Command;
use crate::scene::{NodeId, Scene, SceneError};

/// Replaces the parameters of a star node (one undo step, whatever changed in them).
///
/// Refused, leaving the scene untouched, if the node is missing, is not a star, or a value is
/// out of range.
#[derive(Debug, Clone)]
pub struct SetStar {
    id: NodeId,
    star: StarParams,
    previous: Option<StarParams>,
}

impl SetStar {
    /// Makes `star` the look of node `id`.
    pub fn new(id: NodeId, star: StarParams) -> Self {
        Self {
            id,
            star,
            previous: None,
        }
    }
}

impl Command for SetStar {
    fn label_key(&self) -> &'static str {
        "scene.set_star"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        self.star
            .validate()
            .map_err(|e| SceneError::InvalidStar(e.to_string()))?;
        let node = scene.node_mut(self.id)?;
        let old = node.star.replace(self.star);
        if old.is_none() {
            node.star = None;
            return Err(SceneError::NotAStar(self.id));
        }
        self.previous = old;
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let old = self.previous.take().ok_or(SceneError::NotApplied)?;
        scene.node_mut(self.id)?.star = Some(old);
        Ok(())
    }
}
