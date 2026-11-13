//! Lights and the camera lens: the undo-able commands that edit them.

use space3d_spacekit::{LensParams, LightParams};

use crate::command::Command;
use crate::scene::{NodeId, Scene, SceneError};

impl Scene {
    /// The camera's lens: field of view, aperture and focus.
    pub fn lens(&self) -> &LensParams {
        &self.lens
    }

    /// Every light of the scene with its node, in hierarchy order.
    pub fn lights(&self) -> Vec<(NodeId, LightParams)> {
        self.walk()
            .into_iter()
            .filter_map(|(id, _)| Some((id, self.node(id)?.light?)))
            .collect()
    }
}

/// Replaces the parameters of a light node (one undo step, whatever changed in them).
///
/// Refused, leaving the scene untouched, if the node is missing, is not a light, or a value is
/// out of range.
#[derive(Debug, Clone)]
pub struct SetLight {
    id: NodeId,
    light: LightParams,
    previous: Option<LightParams>,
}

impl SetLight {
    /// Makes `light` the settings of node `id`.
    pub fn new(id: NodeId, light: LightParams) -> Self {
        Self {
            id,
            light,
            previous: None,
        }
    }
}

impl Command for SetLight {
    fn label_key(&self) -> &'static str {
        "scene.set_light"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        self.light
            .validate()
            .map_err(|e| SceneError::InvalidLight(e.to_string()))?;
        let node = scene.node_mut(self.id)?;
        let old = node.light.replace(self.light);
        if old.is_none() {
            node.light = None;
            return Err(SceneError::NotALight(self.id));
        }
        self.previous = old;
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        let old = self.previous.take().ok_or(SceneError::NotApplied)?;
        scene.node_mut(self.id)?.light = Some(old);
        Ok(())
    }
}

/// Replaces the camera's lens (one undo step, whatever changed in it).
#[derive(Debug, Clone)]
pub struct SetLens {
    lens: LensParams,
    previous: Option<LensParams>,
}

impl SetLens {
    /// Sets the lens to `lens`; refused at apply time if a value is out of range.
    pub fn new(lens: LensParams) -> Self {
        Self {
            lens,
            previous: None,
        }
    }
}

impl Command for SetLens {
    fn label_key(&self) -> &'static str {
        "scene.set_lens"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        self.lens
            .validate()
            .map_err(|e| SceneError::InvalidLens(e.to_string()))?;
        self.previous = Some(std::mem::replace(&mut scene.lens, self.lens));
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        scene.lens = self.previous.take().ok_or(SceneError::NotApplied)?;
        Ok(())
    }
}
