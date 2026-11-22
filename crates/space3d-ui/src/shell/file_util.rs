//! Small helpers of the file menu and dialogs.

use std::path::PathBuf;

use egui::Align2;
use glam::DVec3;
use space3d_core::{AddNode, History, NodeKind, PrimitiveKind, Scene, Transform};
use space3d_io::PROJECT_EXTENSION;

use crate::strings;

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

pub(super) fn dialog_window(title: &str) -> egui::Window<'_> {
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
}

/// The "Cancel" button of a dialog, with its tooltip; true when clicked.
pub(super) fn cancel_button(ui: &mut egui::Ui) -> bool {
    ui.button(strings::button_cancel())
        .on_hover_text(strings::button_hint(strings::ButtonHint::Cancel))
        .clicked()
}

/// Project files of a folder, sorted by name (unreadable folder: empty list).
pub(super) fn list_projects(dir: &std::path::Path) -> Vec<PathBuf> {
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

/// The "export the current view as a camera" box of the export dialog: unchecked by default,
/// unavailable while there is no view yet or the file cannot hold a camera (OBJ).
pub(super) fn view_camera_checkbox(ui: &mut egui::Ui, available: bool, with_view: &mut bool) {
    ui.add_enabled(
        available,
        egui::Checkbox::new(with_view, strings::export_view_camera()),
    )
    .on_hover_text(strings::export_view_hint())
    .on_disabled_hover_text(strings::export_view_hint());
}

/// The "export the selection only" box of the export dialog: ticked by the user, unavailable
/// while nothing is selected.
pub(super) fn selection_checkbox(ui: &mut egui::Ui, available: bool, only: &mut bool) {
    ui.add_enabled(
        available,
        egui::Checkbox::new(only, strings::export_selection_only()),
    )
    .on_hover_text(strings::export_selection_hint())
    .on_disabled_hover_text(strings::export_selection_hint());
}
