//! Several commands run and undone as one step.

use crate::command::Command;
use crate::scene::{Scene, SceneError};

/// A list of commands applied in order and undone in reverse, as a single undo step.
///
/// If one command fails, those that already ran are undone and the error is returned, so the
/// scene is left as it was (the contract of [`Command::apply`]). Redo runs the commands again.
#[derive(Debug)]
pub struct Batch {
    label: &'static str,
    commands: Vec<Box<dyn Command>>,
    done: usize,
}

impl Batch {
    /// An empty batch whose undo-step label key is `label`.
    pub fn new(label: &'static str) -> Self {
        Self {
            label,
            commands: Vec::new(),
            done: 0,
        }
    }

    /// Appends a command to run after the ones already in the batch.
    pub fn push(&mut self, command: impl Command + 'static) -> &mut Self {
        self.commands.push(Box::new(command));
        self
    }

    /// Number of commands in the batch.
    pub fn len(&self) -> usize {
        self.commands.len()
    }

    /// Whether the batch holds no command.
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// Undoes the commands that ran, last one first. Stops at the first refusal.
    fn revert(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        while self.done > 0 {
            self.commands[self.done - 1].undo(scene)?;
            self.done -= 1;
        }
        Ok(())
    }
}

impl Command for Batch {
    fn label_key(&self) -> &'static str {
        self.label
    }

    fn apply(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        self.done = 0;
        for index in 0..self.commands.len() {
            if let Err(err) = self.commands[index].apply(scene) {
                // Put the scene back; if that fails too, the scene is in doubt: say so.
                self.revert(scene)?;
                return Err(err);
            }
            self.done = index + 1;
        }
        Ok(())
    }

    fn undo(&mut self, scene: &mut Scene) -> Result<(), SceneError> {
        self.revert(scene)
    }
}
