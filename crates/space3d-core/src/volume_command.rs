//! Local volumes of haze: the undo-able command that edits one.

use space3d_spacekit::VolumeParams;

use crate::command::Command;
use crate::scene::{NodeId, Scene, SceneError};

impl Scene {
    /// Every volume of the scene with its node, in hierarchy order.
    pub fn volumes(&self) -> Vec<(NodeId, VolumeParams)> {
        self.walk()
            .into_iter()
            .filter_map(|(id, _)| Some((id, self.node(id)?.volume?)))
            .collect()
    }
}

/// Replaces the parameters of a volume node (one undo step, whatever changed in them).
///
/// Refused, leaving the scene untouched, if the node is missing, is not a volume, or a value is
/// out of range.
#[derive(Debug, Clone)]
pub struct SetVolume {
    id: NodeId,
    volume: VolumeParams,
    previous: Option<VolumeParams>,
}

impl SetVolume {
    /// Makes `volume` the medium of node `id`.
    pub fn new(id: NodeId, volume: VolumeParams) -> Self {
        Self {
            id,
            volume,
            previous: None,
        }
    }
}

impl Command for SetVolume {
    fn label_key(&self) -> &'static str {
        "scene.set_volume"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        self.volume
            .validate()
            .map_err(|e| SceneError::InvalidVolume(e.to_string()))?;
        let node = scene.node_mut(self.id)?;
        let old = node.volume.replace(self.volume);
        if old.is_none() {
            node.volume = None;
            return Err(SceneError::NotAVolume(self.id));
        }
        self.previous = old;
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let old = self.previous.take().ok_or(SceneError::NotApplied)?;
        scene.node_mut(self.id)?.volume = Some(old);
        Ok(())
    }
}
