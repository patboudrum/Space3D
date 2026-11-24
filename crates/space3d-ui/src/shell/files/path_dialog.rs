//! The built-in path window of the file menu: a text field, the projects of the folder, and the
//! options of an import / export. It is the fallback of the native pickers and the place of the
//! unit / axis / selection choices.

use std::path::PathBuf;

use egui::{Button, Key, Modifiers, RichText, ScrollArea, TextEdit};
use space3d_io::{ModelConvention, ModelFormat, PROJECT_EXTENSION};

use super::super::Shell;
use super::super::convention_ui::convention_fields;
use super::super::file_util::{dialog_window, selection_checkbox, view_camera_checkbox};
use super::{DEFAULT_MODEL_EXTENSION, Dialog, FileRequest, PathMode};
use crate::strings::ButtonHint;
use crate::{strings, theme};

#[derive(Debug)]
pub(super) struct PathDialog {
    pub(super) mode: PathMode,
    pub(super) text: String,
    /// Projects found in the projects folder (Open only).
    pub(super) found: Vec<PathBuf>,
    /// Give the text field focus on the first frame.
    pub(super) focus: bool,
    /// Export only the selected object (Export only; ignored while nothing is selected).
    pub(super) selection_only: bool,
    /// Write the viewport's point of view as a glTF camera (Export only; unchecked by default,
    /// ignored for an OBJ file or while there is no view).
    pub(super) with_view: bool,
    /// Unit and vertical axis of the model file (Import and Export only).
    pub(super) convention: ModelConvention,
    /// The "Browse…" button was pressed: open the system picker.
    pub(super) browse: bool,
}

impl Shell {
    /// Turns the text typed in the dialog into the path to use.
    pub(super) fn resolve(&self, text: &str, mode: PathMode) -> Option<PathBuf> {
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
        if path.extension().is_none() {
            match mode {
                PathMode::SaveAs => path.set_extension(PROJECT_EXTENSION),
                PathMode::Export => path.set_extension(DEFAULT_MODEL_EXTENSION),
                PathMode::Open | PathMode::Import | PathMode::Image => false,
            };
        }
        Some(path)
    }

    pub(super) fn path_dialog(&mut self, ctx: &egui::Context, mut d: PathDialog) -> Option<Dialog> {
        let target = self.resolve(&d.text, d.mode);
        let selected = self.selection;
        // Only a glTF file can hold a camera, and only once the viewport has drawn a view.
        let can_write_view = self.view.is_some()
            && target
                .as_deref()
                .is_some_and(|p| ModelFormat::from_path(p).is_none_or(ModelFormat::holds_camera));
        let writes = matches!(d.mode, PathMode::SaveAs | PathMode::Export);
        let exists = writes && target.as_ref().is_some_and(|p| p.exists());
        let (title, ok_label, ok_hint) = match (d.mode, exists) {
            (PathMode::Open, _) => (
                strings::open_title(),
                strings::button_open(),
                ButtonHint::Open,
            ),
            (PathMode::Import, _) => (
                strings::import_title(),
                strings::button_import(),
                ButtonHint::Import,
            ),
            (PathMode::Image, _) => (
                strings::add_image_title(),
                strings::button_load_image(),
                ButtonHint::LoadImage,
            ),
            (PathMode::SaveAs, false) => (
                strings::save_as_title(),
                strings::button_save(),
                ButtonHint::Save,
            ),
            (PathMode::Export, false) => (
                strings::export_title(),
                strings::button_export(),
                ButtonHint::Export,
            ),
            (_, true) => (
                if d.mode == PathMode::Export {
                    strings::export_title()
                } else {
                    strings::save_as_title()
                },
                strings::button_replace(),
                ButtonHint::Replace,
            ),
        };
        let (mut accept, mut cancel) = (false, false);
        dialog_window(&title).default_width(520.0).show(ctx, |ui| {
            ui.label(strings::path_label());
            let edit = ui.add(TextEdit::singleline(&mut d.text).desired_width(f32::INFINITY));
            if std::mem::take(&mut d.focus) {
                edit.request_focus();
            }
            accept |= edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if matches!(d.mode, PathMode::Import | PathMode::Export) {
                ui.label(RichText::new(strings::model_formats()).color(theme::text_dim()));
            }
            if matches!(d.mode, PathMode::Import | PathMode::Export) {
                convention_fields(ui, &mut d.convention, d.mode == PathMode::Import);
            }
            if d.mode == PathMode::Export {
                selection_checkbox(ui, selected.is_some(), &mut d.selection_only);
                view_camera_checkbox(ui, can_write_view, &mut d.with_view);
            }
            if !d.found.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(strings::projects_found()).color(theme::text_dim()));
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
                ui.label(RichText::new(strings::file_exists()).color(theme::error()));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let hint = strings::button_hint(ok_hint);
                accept |= ui
                    .add_enabled(target.is_some(), Button::new(ok_label))
                    .on_hover_text(&hint)
                    .on_disabled_hover_text(&hint)
                    .clicked();
                cancel |= super::super::file_util::cancel_button(ui);
                if self.files.native
                    && ui
                        .button(strings::button_browse())
                        .on_hover_text(strings::button_hint(ButtonHint::Browse))
                        .clicked()
                {
                    d.browse = true;
                }
            });
        });
        cancel |= ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if cancel {
            return None;
        }
        if std::mem::take(&mut d.browse) {
            self.request_pick(d.mode, &target.clone().unwrap_or_default());
        }
        if accept && let Some(path) = target {
            if d.mode == PathMode::Image {
                self.load_image(path);
                return None;
            }
            let convention = d.convention;
            self.files.request = Some(match d.mode {
                PathMode::Open | PathMode::Image => FileRequest::Open(path),
                PathMode::SaveAs => FileRequest::Save(path),
                PathMode::Import => {
                    self.files.import_convention = convention;
                    FileRequest::Import(path, convention)
                }
                PathMode::Export => {
                    self.files.export_convention = convention;
                    let camera = self
                        .view
                        .filter(|_| d.with_view && can_write_view)
                        .map(|view| view.export_camera());
                    match selected.filter(|_| d.selection_only) {
                        Some(node) => FileRequest::ExportSelection(path, node, convention, camera),
                        None => FileRequest::Export(path, convention, camera),
                    }
                }
            });
            return None;
        }
        Some(Dialog::Path(d))
    }
}
