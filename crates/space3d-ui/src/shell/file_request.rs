//! What the shell asks the application to do on disk, and how a failure is labelled.

use std::path::PathBuf;

use space3d_core::NodeId;
use space3d_io::{ExportCamera, ModelConvention};
use space3d_platform::dialog::PickSpec;

/// A disk operation the shell asks the application to perform.
#[derive(Debug, Clone, PartialEq)]
pub enum FileRequest {
    /// Load the project at this path, then call [`Shell::project_loaded`].
    Open(PathBuf),
    /// Write the current scene to this path, then call [`Shell::project_saved`].
    Save(PathBuf),
    /// Read the model file at this path (glTF or OBJ) written in this unit and vertical axis,
    /// then call [`Shell::model_imported`].
    Import(PathBuf, ModelConvention),
    /// Write the scene's meshes to this model file in this unit and vertical axis, with the
    /// viewport's point of view as a glTF camera if one is given, then call
    /// [`Shell::model_exported`].
    Export(PathBuf, ModelConvention, Option<ExportCamera>),
    /// Write only this object and what hangs under it (and the camera, if given), then call
    /// [`Shell::model_exported`].
    ExportSelection(PathBuf, NodeId, ModelConvention, Option<ExportCamera>),
    /// Open this system file picker on a worker (`space3d_platform::dialog::pick`), then call
    /// [`Shell::picker_opened`] with its channel, or [`Shell::picker_failed`].
    Pick(PickSpec),
    /// Write the scene to this path in the user templates folder (not becoming the project file),
    /// then call [`Shell::template_project_saved`].
    SaveTemplate(PathBuf),
    /// Load the project at this path as an untitled one (a user template), then call
    /// [`Shell::template_loading`] with its channel.
    OpenTemplate(PathBuf),
    /// Delete this user template (its project file and its thumbnail), then list the templates
    /// again with [`Shell::set_user_templates`].
    DeleteTemplate(PathBuf),
    /// List the user templates again ([`Shell::set_user_templates`]).
    ListTemplates,
}

/// Which operation failed, for the message shown to the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileOp {
    /// Opening a project.
    Open,
    /// Saving a project.
    Save,
    /// Importing a model file.
    Import,
    /// Exporting a model file.
    Export,
    /// Loading a picture into the image library.
    Image,
}
