//! The post-processing of the viewport (bloom, TAA): the undo-able command that edits it.

use space3d_spacekit::PostParams;

use crate::command::Command;
use crate::scene::{Scene, SceneError};

impl Scene {
    /// The post-processing the viewport applies (everything off in a new scene).
    pub fn post(&self) -> &PostParams {
        &self.post
    }
}

/// Replaces the post-processing (one undo step, whatever changed in it).
#[derive(Debug, Clone)]
pub struct SetPost {
    post: PostParams,
    previous: Option<PostParams>,
}

impl SetPost {
    /// Sets the post-processing to `post`; refused at apply time if a value is out of range.
    pub fn new(post: PostParams) -> Self {
        Self {
            post,
            previous: None,
        }
    }
}

impl Command for SetPost {
    fn label_key(&self) -> &'static str {
        "scene.set_post"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        self.post
            .validate()
            .map_err(|e| SceneError::InvalidPost(e.to_string()))?;
        self.previous = Some(std::mem::replace(&mut scene.post, self.post));
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        scene.post = self.previous.take().ok_or(SceneError::NotApplied)?;
        Ok(())
    }
}
