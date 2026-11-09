//! Project files in the shell: File menu, shortcuts, path dialog, unsaved-changes guard.
//!
//! The shell never touches the disk: it turns user actions into [`FileRequest`]s that the
//! application performs (with `space3d-io`) and answers through `project_loaded`,
//! `project_saved` and `file_failed`.

use std::path::PathBuf;

use egui::{Align2, Button, Key, Modifiers, RichText, ScrollArea, TextEdit};
use glam::DVec3;
use space3d_core::{AddNode, History, NodeKind, PrimitiveKind, Scene, Transform};
use space3d_io::PROJECT_EXTENSION;

use super::Shell;
use crate::{strings, theme};

/// A disk operation the shell asks the application to perform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileRequest {
    /// Load the project at this path, then call [`Shell::project_loaded`].
    Open(PathBuf),
    /// Write the current scene to this path, then call [`Shell::project_saved`].
    Save(PathBuf),
}

/// Which operation failed, for the message shown to the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileOp {
    /// Opening a project.
    Open,
    /// Saving a project.
    Save,
}

/// Actions that discard the current project and therefore need a confirmation when it is dirty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Guarded {
    New,
    Open,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PathMode {
    Open,
    SaveAs,
}

#[derive(Debug)]
struct PathDialog {
    mode: PathMode,
    text: String,
    /// Projects found in the projects folder (Open only).
    found: Vec<PathBuf>,
    /// Give the text field focus on the first frame.
    focus: bool,
}

#[derive(Debug)]
enum Dialog {
    Path(PathDialog),
    Confirm(Guarded),
}

/// File-related state of the shell.
#[derive(Debug, Default)]
pub(super) struct FileState {
    /// File of the current project (`None` until it is saved or opened).
    path: Option<PathBuf>,
    /// Unsaved changes exist.
    dirty: bool,
    dialog: Option<Dialog>,
    request: Option<FileRequest>,
    projects_dir: Option<PathBuf>,
    /// The user agreed to discard their changes and close the window.
    pub(super) quit: bool,
}

impl FileState {
    pub(super) fn mark_dirty(&mut self) {
        self.dirty = true;
    }
}

/// The scene of a new project: one cube resting on the ground. It is
/// initial state, not a user edit, so it is not undo-able.
pub(super) fn starting_scene() -> Scene {
    let mut scene = Scene::new();
    let mut history = History::default();
    let id = scene.allocate_id();
    let cube = NodeKind::Mesh(PrimitiveKind::Cube);
    let initial = AddNode::new(id, strings::node_kind_name(cube), cube)
        .with_transform(Transform::from_translation(DVec3::new(0.0, 1.0, 0.0)));
    if let Err(err) = history.execute(&mut scene, initial) {
        tracing::error!("cannot create the initial scene: {err}");
    }
    scene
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
    pub fn file_failed(&mut self, op: FileOp, err: &dyn std::fmt::Display) {
        tracing::error!("{op:?} project failed: {err}");
        self.edit_error = Some(match op {
            FileOp::Open => strings::open_failed(err),
            FileOp::Save => strings::save_failed(err),
        });
    }

    pub(super) fn install(&mut self, scene: Scene, path: Option<PathBuf>) {
        self.selection = scene.children(None).first().copied();
        self.face = None;
        self.preview = None;
        self.face_preview = None;
        self.scene = scene;
        self.history.clear();
        self.files.path = path;
        self.files.dirty = false;
        self.edit_error = None;
    }

    fn begin(&mut self, action: Guarded) {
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

    fn save(&mut self) {
        match self.files.path.clone() {
            Some(path) => self.files.request = Some(FileRequest::Save(path)),
            None => self.open_path_dialog(PathMode::SaveAs),
        }
    }

    fn open_path_dialog(&mut self, mode: PathMode) {
        let dir = self.files.projects_dir.clone();
        let text = match (&self.files.path, &dir, mode) {
            (Some(path), _, PathMode::SaveAs) => path.clone(),
            (_, Some(dir), PathMode::SaveAs) => dir.join(format!(
                "{}.{PROJECT_EXTENSION}",
                strings::default_file_stem()
            )),
            (_, Some(dir), PathMode::Open) => dir.join(""),
            (_, None, _) => PathBuf::new(),
        };
        let found = match (mode, dir) {
            (PathMode::Open, Some(dir)) => list_projects(&dir),
            _ => Vec::new(),
        };
        self.files.dialog = Some(Dialog::Path(PathDialog {
            mode,
            text: text.display().to_string(),
            found,
            focus: true,
        }));
    }

    /// Turns the text typed in the dialog into the path to use.
    fn resolve(&self, text: &str, mode: PathMode) -> Option<PathBuf> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let mut path = PathBuf::from(text);
        if let Some(dir) = self
            .files
            .projects_dir
            .as_ref()
            .filter(|_| path.is_relative())
        {
            path = dir.join(path);
        }
        if mode == PathMode::SaveAs && path.extension().is_none() {
            path.set_extension(PROJECT_EXTENSION);
        }
        Some(path)
    }

    /// Ctrl+N / O / S / Shift+S (ignored while a text field or a dialog has the keyboard).
    pub(super) fn file_shortcuts(&mut self, ui: &egui::Ui) {
        if self.files.dialog.is_some() || ui.ctx().egui_wants_keyboard_input() {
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

    /// Content of the "File" menu.
    pub(super) fn file_menu(&mut self, ui: &mut egui::Ui) {
        let entries = [
            (strings::file_new(), "Ctrl+N"),
            (strings::file_open(), "Ctrl+O"),
            (strings::file_save(), "Ctrl+S"),
            (strings::file_save_as(), "Ctrl+Maj+S"),
        ];
        for (index, (label, shortcut)) in entries.into_iter().enumerate() {
            if ui.add(Button::new(label).shortcut_text(shortcut)).clicked() {
                match index {
                    0 => self.begin(Guarded::New),
                    1 => self.begin(Guarded::Open),
                    2 => self.save(),
                    _ => self.open_path_dialog(PathMode::SaveAs),
                }
                ui.close();
            }
        }
    }

    /// Draws the open / save-as / confirmation dialog, if one is showing.
    pub(super) fn show_dialogs(&mut self, ctx: &egui::Context) {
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

    fn path_dialog(&mut self, ctx: &egui::Context, mut d: PathDialog) -> Option<Dialog> {
        let target = self.resolve(&d.text, d.mode);
        let exists = d.mode == PathMode::SaveAs && target.as_ref().is_some_and(|p| p.exists());
        let (title, ok_label) = match (d.mode, exists) {
            (PathMode::Open, _) => (strings::open_title(), strings::button_open()),
            (PathMode::SaveAs, false) => (strings::save_as_title(), strings::button_save()),
            (PathMode::SaveAs, true) => (strings::save_as_title(), strings::button_replace()),
        };
        let (mut accept, mut cancel) = (false, false);
        dialog_window(&title).default_width(520.0).show(ctx, |ui| {
            ui.label(strings::path_label());
            let edit = ui.add(TextEdit::singleline(&mut d.text).desired_width(f32::INFINITY));
            if std::mem::take(&mut d.focus) {
                edit.request_focus();
            }
            accept |= edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if !d.found.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(strings::projects_found()).color(theme::TEXT_DIM));
                ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                    for path in &d.found {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        if ui.selectable_label(false, name).clicked() {
                            d.text = path.display().to_string();
                        }
                    }
                });
            }
            if exists {
                ui.label(RichText::new(strings::file_exists()).color(theme::ERROR));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                accept |= ui
                    .add_enabled(target.is_some(), Button::new(ok_label))
                    .clicked();
                cancel |= ui.button(strings::button_cancel()).clicked();
            });
        });
        cancel |= ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if cancel {
            return None;
        }
        if accept && let Some(path) = target {
            self.files.request = Some(match d.mode {
                PathMode::Open => FileRequest::Open(path),
                PathMode::SaveAs => FileRequest::Save(path),
            });
            return None;
        }
        Some(Dialog::Path(d))
    }
}

pub(super) fn dialog_window(title: &str) -> egui::Window<'_> {
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
}

/// Project files of a folder, sorted by name (unreadable folder: empty list).
fn list_projects(dir: &std::path::Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == PROJECT_EXTENSION))
        .collect();
    files.sort();
    files.truncate(100);
    files
}

#[cfg(test)]
#[path = "file_tests.rs"]
mod tests;
