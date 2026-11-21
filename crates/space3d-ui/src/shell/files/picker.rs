//! Native file pickers (ADR-0160). The shell asks the application to open the system dialog
//! ([`FileRequest::Pick`]); the application opens it on a worker (`space3d-platform`) and hands
//! over the channel the answer comes through. A modal window shows meanwhile (nothing can be
//! edited, so "Open" cannot discard changes made while the picker was up).
//!
//! Open and Save as go straight to the picker; Import and Export keep their window (unit, axis,
//! "selection only") and gain a "Browse…" button that fills the path field. When no system
//! dialog can be shown the shell falls back to its own path window for good.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use egui::ProgressBar;
use space3d_io::PROJECT_EXTENSION;
use space3d_platform::dialog::{FileFilter, PickKind, PickOutcome, PickSpec};

use super::super::Shell;
use super::super::file_failure::FileFailure;
use super::{Dialog, FileOp, FileRequest, PathMode};
use crate::strings;

/// How often the window is redrawn while the picker is up.
const REFRESH: Duration = Duration::from_millis(100);

/// A system picker that is up (or about to be, until the application attaches its channel).
#[derive(Debug)]
pub(super) struct Picking {
    mode: PathMode,
    receiver: Option<Receiver<PickOutcome>>,
}

/// Extensions of the model files the importer and exporter read and write.
const MODEL_EXTENSIONS: [&str; 5] = ["glb", "gltf", "obj", "stl", "ply"];

/// The dialog to show for `mode`, starting from `start` (a folder, or a file to propose).
pub(super) fn pick_spec(mode: PathMode, start: &Path) -> PickSpec {
    let (kind, title, filter) = match mode {
        PathMode::Open => (PickKind::Open, strings::open_title(), project_filter()),
        PathMode::SaveAs => (PickKind::Save, strings::save_as_title(), project_filter()),
        PathMode::Import => (PickKind::Open, strings::import_title(), model_filter()),
        PathMode::Export => (PickKind::Save, strings::export_title(), model_filter()),
        PathMode::Image => (PickKind::Open, strings::add_image_title(), image_filter()),
    };
    let text = start.as_os_str().to_string_lossy();
    let folder = start.is_dir() || text.ends_with(['/', '\\']);
    let (directory, name) = if folder {
        (Some(start.to_path_buf()), None)
    } else {
        let name = start.file_name().map(|n| n.to_string_lossy().into_owned());
        let dir = start.parent().filter(|p| !p.as_os_str().is_empty());
        (dir.map(Path::to_path_buf), name)
    };
    PickSpec {
        kind,
        title,
        directory,
        file_name: name.filter(|_| kind == PickKind::Save),
        filters: vec![filter],
    }
}

fn project_filter() -> FileFilter {
    FileFilter {
        name: strings::pick_filter_projects(),
        extensions: vec![PROJECT_EXTENSION.to_owned()],
    }
}

fn image_filter() -> FileFilter {
    FileFilter {
        name: strings::pick_filter_images(),
        extensions: vec!["png".to_owned()],
    }
}

fn model_filter() -> FileFilter {
    FileFilter {
        name: strings::pick_filter_models(),
        extensions: MODEL_EXTENSIONS.map(str::to_owned).to_vec(),
    }
}

/// The path a "Save as" picker returned, with the project extension if the user typed none.
fn with_project_extension(mut path: PathBuf) -> PathBuf {
    if path.extension().is_none() {
        path.set_extension(PROJECT_EXTENSION);
    }
    path
}

fn op_of(mode: PathMode) -> FileOp {
    match mode {
        PathMode::Open => FileOp::Open,
        PathMode::SaveAs => FileOp::Save,
        PathMode::Import => FileOp::Import,
        PathMode::Export => FileOp::Export,
        PathMode::Image => FileOp::Image,
    }
}

impl Shell {
    /// Whether the application can open system pickers (it says so at startup). Off, the shell
    /// only uses its own path window.
    pub fn set_native_dialogs(&mut self, on: bool) {
        self.files.native = on;
    }

    /// `true` while a system picker is up.
    pub fn picking_file(&self) -> bool {
        self.files.picking.is_some()
    }

    /// The application opened the picker asked for by [`FileRequest::Pick`]; its answer comes
    /// through `receiver`.
    pub fn picker_opened(&mut self, receiver: Receiver<PickOutcome>) {
        if let Some(picking) = &mut self.files.picking {
            picking.receiver = Some(receiver);
        }
    }

    /// The application could not open the picker: report it and use the built-in window.
    pub fn picker_failed(&mut self, err: impl Into<FileFailure>) {
        if let Some(picking) = self.files.picking.take() {
            self.file_failed(op_of(picking.mode), err);
            self.fall_back(picking.mode);
        }
    }

    /// Opens the picker for `mode` starting at `start`, unless one is already up.
    pub(super) fn request_pick(&mut self, mode: PathMode, start: &Path) {
        if self.files.picking.is_some() {
            return;
        }
        self.files.request = Some(FileRequest::Pick(pick_spec(mode, start)));
        self.files.picking = Some(Picking {
            mode,
            receiver: None,
        });
    }

    /// From now on use the built-in window; show it now if it was the picker that was wanted.
    fn fall_back(&mut self, mode: PathMode) {
        self.files.native = false;
        self.notice = Some(strings::picker_unavailable());
        if matches!(mode, PathMode::Open | PathMode::SaveAs | PathMode::Image) {
            self.open_path_dialog(mode);
        }
    }

    /// Takes the answer of the picker if it is there. Never waits.
    pub(in crate::shell) fn poll_picker(&mut self, ctx: &egui::Context) {
        let Some(picking) = &self.files.picking else {
            return;
        };
        let Some(receiver) = &picking.receiver else {
            ctx.request_repaint(); // the application attaches the channel after this frame
            return;
        };
        let outcome = match receiver.try_recv() {
            Ok(outcome) => outcome,
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(REFRESH);
                return;
            }
            Err(TryRecvError::Disconnected) => {
                let mode = picking.mode;
                self.files.picking = None;
                return self.file_failed(op_of(mode), FileFailure::WorkerStopped);
            }
        };
        let Some(picking) = self.files.picking.take() else {
            return;
        };
        self.picked(picking.mode, outcome);
    }

    fn picked(&mut self, mode: PathMode, outcome: PickOutcome) {
        let path = match outcome {
            PickOutcome::Cancelled => return,
            PickOutcome::Unavailable => return self.fall_back(mode),
            PickOutcome::Picked(path) => path,
        };
        match mode {
            PathMode::Open => self.files.request = Some(FileRequest::Open(path)),
            PathMode::SaveAs => {
                self.files.request = Some(FileRequest::Save(with_project_extension(path)));
            }
            PathMode::Image => self.load_image(path),
            PathMode::Import | PathMode::Export => {
                if let Some(Dialog::Path(dialog)) = &mut self.files.dialog
                    && dialog.mode == mode
                {
                    dialog.text = path.display().to_string();
                    dialog.focus = false;
                }
            }
        }
    }

    /// Modal window while the system picker is up; "Cancel" drops its answer.
    pub(in crate::shell) fn show_picker(&mut self, ctx: &egui::Context) {
        if self.files.picking.is_none() {
            return;
        }
        let mut cancel = false;
        egui::Modal::new(egui::Id::new("file_picker")).show(ctx, |ui| {
            ui.label(strings::picker_open());
            ui.add(ProgressBar::new(0.0).desired_width(320.0).animate(true));
            cancel = ui.button(strings::button_cancel()).clicked();
        });
        if cancel {
            self.files.picking = None;
        }
    }
}

#[cfg(test)]
#[path = "picker_tests.rs"]
mod tests;
