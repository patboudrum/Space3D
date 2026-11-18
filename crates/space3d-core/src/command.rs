//! The command system: every scene edit is a [`Command`] run through a [`History`],
//! which gives undo / redo for free.

use std::fmt::Debug;

use crate::scene::{Scene, SceneError};

/// An undo-able scene edit.
///
/// Contract: `apply` then `undo` restores the scene exactly (same ids, same order), and a
/// failing call leaves the scene unchanged. `apply` is called again for redo, so it must
/// recompute whatever it needs from the scene.
pub trait Command: Debug + Send {
    /// Stable key identifying the kind of edit; the UI maps it to a translated label.
    fn label_key(&self) -> &'static str;
    /// Performs the edit.
    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError>;
    /// Reverts the edit; only called after a successful `apply`.
    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError>;
}

/// Default maximum number of undo steps kept.
pub const DEFAULT_MAX_DEPTH: usize = 500;

/// Undo / redo stacks.
#[derive(Debug)]
pub struct History {
    undo: Vec<Box<dyn Command>>,
    redo: Vec<Box<dyn Command>>,
    max_depth: usize,
}

impl Default for History {
    fn default() -> Self {
        Self::with_max_depth(DEFAULT_MAX_DEPTH)
    }
}

impl History {
    /// A history keeping at most `max_depth` undo steps (oldest dropped first).
    pub fn with_max_depth(max_depth: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            max_depth: max_depth.max(1),
        }
    }

    /// Applies `command` and records it. A failing command is not recorded and the redo
    /// stack is kept. A successful one clears the redo stack.
    pub fn execute(
        &mut self,
        scene: &mut Scene,
        mut command: impl Command + 'static,
    ) -> Result<(), SceneError> {
        command.apply(scene)?;
        scene.resolve_links();
        self.redo.clear();
        self.undo.push(Box::new(command));
        if self.undo.len() > self.max_depth {
            self.undo.remove(0);
        }
        Ok(())
    }

    /// Undoes the last command; returns its label key, or `None` if there was nothing to undo.
    /// If the revert fails the command stays on the undo stack.
    pub fn undo(&mut self, scene: &mut Scene) -> Result<Option<&'static str>, SceneError> {
        let Some(mut command) = self.undo.pop() else {
            return Ok(None);
        };
        let key = command.label_key();
        match command.undo(scene) {
            Ok(()) => {
                scene.resolve_links();
                self.redo.push(command);
                Ok(Some(key))
            }
            Err(err) => {
                self.undo.push(command);
                Err(err)
            }
        }
    }

    /// Redoes the last undone command; returns its label key, or `None` if there was nothing.
    pub fn redo(&mut self, scene: &mut Scene) -> Result<Option<&'static str>, SceneError> {
        let Some(mut command) = self.redo.pop() else {
            return Ok(None);
        };
        let key = command.label_key();
        match command.apply(scene) {
            Ok(()) => {
                scene.resolve_links();
                self.undo.push(command);
                Ok(Some(key))
            }
            Err(err) => {
                self.redo.push(command);
                Err(err)
            }
        }
    }

    /// Label key of the command `undo` would revert.
    pub fn undo_label(&self) -> Option<&'static str> {
        self.undo.last().map(|c| c.label_key())
    }

    /// Label key of the command `redo` would re-apply.
    pub fn redo_label(&self) -> Option<&'static str> {
        self.redo.last().map(|c| c.label_key())
    }

    /// Number of steps that can be undone.
    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }

    /// Number of steps that can be redone.
    pub fn redo_len(&self) -> usize {
        self.redo.len()
    }

    /// Forgets all history (e.g. after loading a project).
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}
