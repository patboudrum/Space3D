//! The compositing graph stored in the project, and the undo-able command that edits it.
//!
//! The graph itself belongs to `space3d-compositor` (which needs the GPU stack); the scene only
//! keeps it as an opaque JSON document, which the application validates when it reads it back.
//! That keeps this crate headless and light, and lets the compositor evolve its node set without
//! touching the project model.

use serde_json::Value;

use crate::command::Command;
use crate::scene::{Scene, SceneError};

impl Scene {
    /// The compositing graph as a JSON document, or `None` while it is still the starting graph.
    pub fn compositing(&self) -> Option<&Value> {
        self.compositing.as_ref()
    }
}

/// Checks the shape the scene accepts for a compositing document: a JSON object.
pub(crate) fn check(graph: &Value) -> Result<(), SceneError> {
    if graph.is_object() {
        Ok(())
    } else {
        Err(SceneError::InvalidCompositing(
            "the graph must be a JSON object".into(),
        ))
    }
}

/// Replaces the compositing graph (one undo step, whatever changed in it). `None` goes back to
/// the starting graph.
#[derive(Debug, Clone)]
pub struct SetCompositing {
    graph: Option<Value>,
    previous: Option<Option<Value>>,
}

impl SetCompositing {
    /// Sets the graph to `graph`; refused at apply time if it is not a JSON object.
    pub fn new(graph: Option<Value>) -> Self {
        Self {
            graph,
            previous: None,
        }
    }
}

impl Command for SetCompositing {
    fn label_key(&self) -> &'static str {
        "scene.set_compositing"
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        if let Some(graph) = &self.graph {
            check(graph)?;
        }
        self.previous = Some(std::mem::replace(
            &mut scene.compositing,
            self.graph.clone(),
        ));
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        scene.compositing = self.previous.take().ok_or(SceneError::NotApplied)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::History;

    #[test]
    fn set_undo_redo_restores_the_graph_exactly() {
        let mut scene = Scene::new();
        let mut history = History::default();
        assert_eq!(scene.compositing(), None);
        let a = json!({"nodes": [1]});
        let b = json!({"nodes": [1, 2]});
        history
            .execute(&mut scene, SetCompositing::new(Some(a.clone())))
            .unwrap();
        history
            .execute(&mut scene, SetCompositing::new(Some(b.clone())))
            .unwrap();
        assert_eq!(scene.compositing(), Some(&b));
        history.undo(&mut scene).unwrap();
        assert_eq!(scene.compositing(), Some(&a));
        history.undo(&mut scene).unwrap();
        assert_eq!(scene.compositing(), None);
        history.redo(&mut scene).unwrap();
        history.redo(&mut scene).unwrap();
        assert_eq!(scene.compositing(), Some(&b));
        assert_eq!(history.undo_label(), Some("scene.set_compositing"));
    }

    #[test]
    fn a_document_that_is_not_an_object_is_refused_and_changes_nothing() {
        let mut scene = Scene::new();
        let mut history = History::default();
        let err = history
            .execute(&mut scene, SetCompositing::new(Some(json!([1, 2]))))
            .unwrap_err();
        assert!(matches!(err, SceneError::InvalidCompositing(_)));
        assert_eq!(scene.compositing(), None);
        assert_eq!(history.undo_len(), 0);
    }
}
