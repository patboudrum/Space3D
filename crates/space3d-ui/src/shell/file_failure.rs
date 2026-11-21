//! Why a disk operation failed, as the shell is told by the application.
//!
//! The error types keep their English messages (for the log); `strings::file_errors` turns each
//! variant into a sentence in the selected language.

use space3d_core::SceneError;
use space3d_io::{ImageIoError, ModelIoError, ProjectIoError};
use thiserror::Error;

/// The failure of an open, save, import or export.
#[derive(Debug, Error)]
pub enum FileFailure {
    /// A project could not be read or written.
    #[error(transparent)]
    Project(#[from] ProjectIoError),
    /// A model file could not be read or written.
    #[error(transparent)]
    Model(#[from] ModelIoError),
    /// A picture file could not be read.
    #[error(transparent)]
    Picture(#[from] ImageIoError),
    /// The scene refused the imported model.
    #[error(transparent)]
    Scene(#[from] SceneError),
    /// The thread that reads the project could not be started.
    #[error("cannot start the reading worker: {0}")]
    WorkerStart(std::io::Error),
    /// The thread that reads the project ended without answering.
    #[error("the reading worker stopped unexpectedly")]
    WorkerStopped,
}
