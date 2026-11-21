//! Project files in the shell: File menu, shortcuts, path dialog, unsaved-changes guard.
//!
//! The shell never touches the disk: it turns user actions into [`FileRequest`]s that the
//! application performs (with `space3d-io`) and answers through `project_loaded`,
//! `project_saved` and `file_failed`.

use std::path::PathBuf;

use egui::{Key, Modifiers};
use space3d_core::Scene;
use space3d_io::{ModelConvention, PROJECT_EXTENSION};

use super::Shell;
use super::file_failure::FileFailure;
pub(super) use super::file_request::{FileOp, FileRequest};
use super::file_util::{dialog_window, list_projects, starting_scene};
use crate::strings;

mod path_dialog;
mod picker;

/// Extension given to an export path typed without one.
const DEFAULT_MODEL_EXTENSION: &str = "glb";

/// Actions that discard the current project and therefore need a confirmation when it is dirty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Guarded {
    New,
    Open,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PathMode {
    Open,
    SaveAs,
    Import,
    Export,
    /// A picture for the image library.
    Image,
}

use path_dialog::PathDialog;

#[derive(Debug)]
enum Dialog {
    Path(PathDialog),
    Confirm(Guarded),
}

/// File-related state of the shell.
#[derive(Debug, Default)]
pub(super) struct FileState {
    /// File of the current project (`None` until it is saved or opened).
    pub(super) path: Option<PathBuf>,
    /// Unsaved changes exist.
    dirty: bool,
    dialog: Option<Dialog>,
    request: Option<FileRequest>,
    /// The application can open system pickers (see `picker`).
    native: bool,
    /// A system picker is up.
    picking: Option<picker::Picking>,
    pub(super) projects_dir: Option<PathBuf>,
    /// What the user last chose for the files they import, and for the ones they export.
    import_convention: ModelConvention,
    export_convention: ModelConvention,
    /// The image export (dialog, progress, request).
    pub(super) image: super::image_export::ImageExportState,
    /// The user agreed to discard their changes and close the window.
    pub(super) quit: bool,
}

impl FileState {
    pub(super) fn mark_dirty(&mut self) {
        self.dirty = true;
    }
}

impl Shell {
    /// Folder proposed by the open / save dialogs.
    pub fn set_projects_dir(&mut self, dir: Option<PathBuf>) {
        self.files.projects_dir = dir;
    }

    /// The disk operation the user asked for, if any (call once per frame).
    pub fn take_file_request(&mut self) -> Option<FileRequest> {
        self.files.request.take()
    }

    /// Window title: project name, `*` when there are unsaved changes.
    pub fn title(&self) -> String {
        let name = self
            .files
            .path
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().into_owned());
        strings::window_title(
            name.as_deref().unwrap_or(&strings::untitled()),
            self.files.dirty,
        )
    }

    /// `true` if the project has changes that are not saved.
    pub fn has_unsaved_changes(&self) -> bool {
        self.files.dirty
    }

    /// Replaces the project by a freshly loaded one (history and selection are reset).
    pub fn project_loaded(&mut self, scene: Scene, path: PathBuf) {
        self.install(scene, Some(path));
    }

    /// The scene was written to `path`: it becomes the project file and the project is clean.
    pub fn project_saved(&mut self, path: PathBuf) {
        self.files.path = Some(path);
        self.files.dirty = false;
        self.edit_error = None;
    }

    /// Reports a failed disk operation (log + status bar).
    pub fn file_failed(&mut self, op: FileOp, err: impl Into<FileFailure>) {
        let err = err.into();
        // The log keeps the English message; the status bar gets the translated sentence.
        tracing::error!("{op:?} failed: {err}");
        self.edit_error = Some(match op {
            FileOp::Open => strings::open_failed(&err),
            FileOp::Save => strings::save_failed(&err),
            FileOp::Import => strings::import_failed(&err),
            FileOp::Export => strings::export_failed(&err),
            FileOp::Image => strings::image_load_failed(&err),
        });
    }

    pub(super) fn install(&mut self, mut scene: Scene, path: Option<PathBuf>) {
        // A result computed for the old scene must not land on the new one.
        self.cancel_boolean();
        self.cancel_apply();
        self.cancel_stack_job();
        self.cancel_live_stacks();
        scene.set_deferred_booleans(true);
        self.clear_boolean_preview();
        self.selection = scene.children(None).first().copied();
        self.faces.clear();
        self.preview = None;
        self.face_preview = None;
        self.scene = scene;
        self.history.clear();
        self.files.path = path;
        self.files.dirty = false;
        self.edit_error = None;
        self.sync_composite();
    }

    pub(super) fn begin(&mut self, action: Guarded) {
        if self.files.picking.is_some() {
            return;
        }
        if self.files.dirty {
            self.files.dialog = Some(Dialog::Confirm(action));
        } else {
            self.run(action);
        }
    }

    fn run(&mut self, action: Guarded) {
        match action {
            Guarded::New => self.install(starting_scene(), None),
            Guarded::Open => self.open_path_dialog(PathMode::Open),
            Guarded::Quit => self.files.quit = true,
        }
    }

    /// Starts closing the window: `true` if nothing needs confirming.
    pub(super) fn begin_quit(&mut self) -> bool {
        if !self.files.dirty {
            return true;
        }
        self.files.dialog = Some(Dialog::Confirm(Guarded::Quit));
        false
    }

    pub(super) fn save(&mut self) {
        match self.files.path.clone() {
            Some(path) => self.files.request = Some(FileRequest::Save(path)),
            None => self.open_path_dialog(PathMode::SaveAs),
        }
    }

    /// The file or folder a dialog of this kind proposes first.
    fn default_path(&self, mode: PathMode) -> PathBuf {
        let dir = self.files.projects_dir.as_deref();
        let named = |ext| dir.map(|d| d.join(format!("{}.{ext}", strings::default_file_stem())));
        match (&self.files.path, dir, mode) {
            (Some(path), _, PathMode::SaveAs) => path.clone(),
            (_, _, PathMode::SaveAs) => named(PROJECT_EXTENSION).unwrap_or_default(),
            (_, Some(dir), PathMode::Open | PathMode::Import | PathMode::Image) => dir.join(""),
            (Some(path), _, PathMode::Export) => path.with_extension(DEFAULT_MODEL_EXTENSION),
            (_, _, PathMode::Export) => named(DEFAULT_MODEL_EXTENSION).unwrap_or_default(),
            (_, None, _) => PathBuf::new(),
        }
    }

    pub(super) fn open_path_dialog(&mut self, mode: PathMode) {
        if self.files.picking.is_some() {
            return;
        }
        let start = self.default_path(mode);
        if self.files.native && matches!(mode, PathMode::Open | PathMode::SaveAs | PathMode::Image)
        {
            return self.request_pick(mode, &start);
        }
        let found = match (mode, &self.files.projects_dir) {
            (PathMode::Open, Some(dir)) => list_projects(dir),
            _ => Vec::new(),
        };
        self.files.dialog = Some(Dialog::Path(PathDialog {
            mode,
            text: start.display().to_string(),
            found,
            focus: true,
            selection_only: false,
            with_view: false,
            convention: match mode {
                PathMode::Import => self.files.import_convention,
                PathMode::Export => self.files.export_convention,
                PathMode::Open | PathMode::SaveAs | PathMode::Image => ModelConvention::SCENE,
            },
            browse: false,
        }));
    }

    /// Ctrl+N / O / S / Shift+S (ignored while a text field or a dialog has the keyboard).
    pub(super) fn file_shortcuts(&mut self, ui: &egui::Ui) {
        if self.files.dialog.is_some()
            || self.files.picking.is_some()
            || ui.ctx().egui_wants_keyboard_input()
        {
            return;
        }
        let pressed =
            |ui: &egui::Ui, mods: Modifiers, key| ui.input_mut(|i| i.consume_key(mods, key));
        if pressed(ui, Modifiers::COMMAND | Modifiers::SHIFT, Key::S) {
            self.open_path_dialog(PathMode::SaveAs);
        } else if pressed(ui, Modifiers::COMMAND, Key::S) {
            self.save();
        } else if pressed(ui, Modifiers::COMMAND, Key::O) {
            self.begin(Guarded::Open);
        } else if pressed(ui, Modifiers::COMMAND, Key::N) {
            self.begin(Guarded::New);
        }
    }

    /// Draws the open / save-as / confirmation dialog, if one is showing.
    pub(super) fn show_dialogs(&mut self, ctx: &egui::Context) {
        self.show_image_export(ctx);
        let Some(dialog) = self.files.dialog.take() else {
            return;
        };
        let next = match dialog {
            Dialog::Confirm(action) => self.confirm_dialog(ctx, action),
            Dialog::Path(dialog) => self.path_dialog(ctx, dialog),
        };
        // An accepted dialog may have opened the next one (discard, then pick a file).
        if self.files.dialog.is_none() {
            self.files.dialog = next;
        }
    }

    fn confirm_dialog(&mut self, ctx: &egui::Context, action: Guarded) -> Option<Dialog> {
        let (mut discard, mut cancel) = (false, false);
        dialog_window(&strings::unsaved_title()).show(ctx, |ui| {
            ui.label(strings::unsaved_body());
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                discard = ui.button(strings::button_discard()).clicked();
                cancel = ui.button(strings::button_cancel()).clicked();
            });
        });
        cancel |= ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if discard {
            self.run(action);
            return None;
        }
        (!cancel).then_some(Dialog::Confirm(action))
    }
}

#[cfg(test)]
#[path = "export_view_tests.rs"]
mod export_view_tests;

#[cfg(test)]
#[path = "file_tests.rs"]
mod tests;
