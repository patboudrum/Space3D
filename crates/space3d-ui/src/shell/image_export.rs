//! Image export in the shell: the dialog (file and resolution), the progress window and the
//! result. Like the other files, the work itself (drawing the tiles, writing the PNG) is the
//! application's: the shell hands it an [`ImageRequest`] and is told how it goes.

use std::path::{Path, PathBuf};

use egui::{Button, ComboBox, Key, Modifiers, ProgressBar, RichText, TextEdit};

use super::file_util::dialog_window;
use super::{ImageFailure, Shell};
use crate::strings::ButtonHint;
use crate::{strings, theme};

/// Extension given to an image path typed without one.
const IMAGE_EXTENSION: &str = "png";

/// Resolutions offered, in pixels.
pub const IMAGE_SIZES: [[u32; 2]; 4] = [[1920, 1080], [3840, 2160], [7680, 4320], [4096, 4096]];

/// One of the images a render can be exported as (see ADR-0044).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImagePass {
    /// The finished picture.
    Beauty,
    /// Distance to the surface along the view axis.
    Depth,
    /// World-space normals.
    Normal,
    /// The light the surfaces emit alone.
    Emission,
    /// One colour per object, for masks.
    Id,
    /// Ambient occlusion alone.
    Ao,
}

impl ImagePass {
    /// Every pass, in the order of the dialog.
    pub const ALL: [Self; 6] = [
        Self::Beauty,
        Self::Depth,
        Self::Normal,
        Self::Emission,
        Self::Id,
        Self::Ao,
    ];
}

/// An image the user asked the application to export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageRequest {
    /// Where to write the PNG of the picture; the other passes go next to it (`name.depth.png`).
    pub path: PathBuf,
    /// Size of the image in pixels.
    pub size: [u32; 2],
    /// The passes to write (at least one), in the order of [`ImagePass::ALL`].
    pub passes: Vec<ImagePass>,
}

#[derive(Debug)]
struct ImageDialog {
    text: String,
    size: usize,
    focus: bool,
    passes: [bool; ImagePass::ALL.len()],
}

/// State of the image export in the shell.
#[derive(Debug, Default)]
pub(super) struct ImageExportState {
    dialog: Option<ImageDialog>,
    request: Option<ImageRequest>,
    /// Share done of the export in progress (`None` when there is none).
    progress: Option<f32>,
    cancel: bool,
    /// The resolution chosen last time.
    size: usize,
    /// The passes chosen last time (none yet: the picture alone).
    passes: [bool; ImagePass::ALL.len()],
}

impl Shell {
    /// The export the user asked for, if any (call once per frame).
    pub fn take_image_request(&mut self) -> Option<ImageRequest> {
        self.files.image.request.take()
    }

    /// `true` once if the user cancelled the export in progress.
    pub fn take_image_cancel(&mut self) -> bool {
        std::mem::take(&mut self.files.image.cancel)
    }

    /// Sets the progress of the export (`None` when none is running).
    pub fn set_image_progress(&mut self, progress: Option<f32>) {
        self.files.image.progress = progress;
    }

    /// Asks the application for an export (the same way the dialog does).
    pub(super) fn request_image(&mut self, request: ImageRequest) {
        self.files.image.request = Some(request);
    }

    /// The image was written.
    pub fn image_exported(&mut self, path: &Path, size: [u32; 2]) {
        self.files.image.progress = None;
        if self.thumbnail_done(path) {
            return;
        }
        self.edit_error = None;
        self.notice = Some(strings::image_done(path, size));
    }

    /// The export failed (log + status bar).
    pub fn image_failed(&mut self, failure: impl Into<ImageFailure>) {
        let failure = failure.into();
        tracing::error!("image export failed: {failure}");
        self.files.image.progress = None;
        self.notice = None;
        self.edit_error = Some(strings::image_failed(&failure));
        self.thumbnail_lost();
    }

    /// The export was cancelled: nothing was kept.
    pub fn image_cancelled(&mut self) {
        self.files.image.progress = None;
        self.edit_error = None;
        self.notice = Some(strings::image_cancelled());
        self.thumbnail_lost();
    }

    pub(super) fn open_image_dialog(&mut self) {
        let stem = self
            .files
            .path
            .as_ref()
            .and_then(|p| p.file_stem())
            .map_or_else(strings::default_file_stem, |s| {
                s.to_string_lossy().into_owned()
            });
        let name = format!("{stem}.{IMAGE_EXTENSION}");
        let text = match (&self.files.path, &self.files.projects_dir) {
            (Some(path), _) => path.with_file_name(name),
            (None, Some(dir)) => dir.join(name),
            (None, None) => PathBuf::from(name),
        };
        self.files.image.dialog = Some(ImageDialog {
            text: text.display().to_string(),
            size: self.files.image.size.min(IMAGE_SIZES.len() - 1),
            focus: true,
            passes: if self.files.image.passes.iter().any(|&on| on) {
                self.files.image.passes
            } else {
                [true, false, false, false, false, false]
            },
        });
    }

    /// The path to write: relative paths go to the projects folder, `.png` is added.
    pub(super) fn image_path(&self, text: &str) -> Option<PathBuf> {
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
            path.set_extension(IMAGE_EXTENSION);
        }
        Some(path)
    }

    /// Draws the export dialog and, while an export runs, its progress window.
    pub(super) fn show_image_export(&mut self, ctx: &egui::Context) {
        if let Some(progress) = self.files.image.progress {
            let mut cancel = false;
            dialog_window(&strings::image_title()).show(ctx, |ui| {
                let percent = (progress * 100.0).clamp(0.0, 100.0);
                ui.label(strings::image_progress(percent as u32));
                ui.add(ProgressBar::new(progress.clamp(0.0, 1.0)).desired_width(320.0));
                cancel = super::file_util::cancel_button(ui);
            });
            self.files.image.cancel |=
                cancel || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            return;
        }
        let Some(mut d) = self.files.image.dialog.take() else {
            return;
        };
        let target = self.image_path(&d.text);
        let exists = target.as_ref().is_some_and(|p| p.exists());
        let (mut accept, mut cancel) = (false, false);
        dialog_window(&strings::image_title())
            .default_width(520.0)
            .show(ctx, |ui| {
                ui.label(strings::path_label());
                let edit = ui.add(TextEdit::singleline(&mut d.text).desired_width(f32::INFINITY));
                if std::mem::take(&mut d.focus) {
                    edit.request_focus();
                }
                accept |= edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                ui.horizontal(|ui| {
                    ui.label(strings::image_size_label());
                    ComboBox::from_id_salt("image_export_size")
                        .selected_text(strings::image_size_option(d.size, IMAGE_SIZES[d.size]))
                        .show_ui(ui, |ui| {
                            for (i, size) in IMAGE_SIZES.into_iter().enumerate() {
                                ui.selectable_value(
                                    &mut d.size,
                                    i,
                                    strings::image_size_option(i, size),
                                );
                            }
                        });
                });
                ui.label(strings::image_passes_label());
                for (i, pass) in ImagePass::ALL.into_iter().enumerate() {
                    ui.checkbox(&mut d.passes[i], strings::image_pass(pass))
                        .on_hover_text(strings::image_pass_hint(pass));
                }
                ui.label(RichText::new(strings::image_hint()).color(theme::text_dim()));
                if exists {
                    ui.label(RichText::new(strings::file_exists()).color(theme::error()));
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let (label, hint) = if exists {
                        (strings::button_replace(), ButtonHint::Replace)
                    } else {
                        (strings::image_button(), ButtonHint::ExportImage)
                    };
                    let hint = strings::button_hint(hint);
                    let ready = target.is_some() && d.passes.iter().any(|&on| on);
                    accept |= ui
                        .add_enabled(ready, Button::new(label))
                        .on_hover_text(&hint)
                        .on_disabled_hover_text(&hint)
                        .clicked();
                    cancel |= super::file_util::cancel_button(ui);
                });
            });
        cancel |= ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        self.files.image.size = d.size;
        self.files.image.passes = d.passes;
        if cancel {
            return;
        }
        if accept && let Some(path) = target.filter(|_| d.passes.iter().any(|&on| on)) {
            self.files.image.request = Some(ImageRequest {
                path,
                size: IMAGE_SIZES[d.size],
                passes: chosen(&d.passes),
            });
            return;
        }
        self.files.image.dialog = Some(d);
    }
}

/// The passes whose box is ticked, in dialog order.
fn chosen(on: &[bool; ImagePass::ALL.len()]) -> Vec<ImagePass> {
    ImagePass::ALL
        .into_iter()
        .zip(on)
        .filter_map(|(pass, &on)| on.then_some(pass))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use egui::RawInput;

    use super::*;
    use crate::{GpuSummary, Layouts};

    fn shell() -> (egui::Context, Shell) {
        let ctx = egui::Context::default();
        crate::apply_theme(&ctx);
        let gpu = GpuSummary {
            name: "test".into(),
            backend: "Vulkan".into(),
            device_type: "Cpu".into(),
        };
        (ctx, Shell::new(Layouts::default(), gpu))
    }

    fn frame(ctx: &egui::Context, shell: &mut Shell) {
        let mut output = ctx.run_ui(RawInput::default(), |ui| shell.show(ui));
        output.textures_delta.clear();
    }

    #[test]
    fn the_dialog_proposes_a_png_in_the_projects_folder() {
        let (ctx, mut shell) = shell();
        shell.set_projects_dir(Some(PathBuf::from("/proj")));
        shell.open_image_dialog();
        frame(&ctx, &mut shell);
        let text = &shell.files.image.dialog.as_ref().expect("dialog open").text;
        assert!(
            text.starts_with("/proj/") && text.ends_with(".png"),
            "{text}"
        );
        assert_eq!(shell.take_image_request(), None);
    }

    #[test]
    fn a_path_without_extension_becomes_a_png_in_the_projects_folder() {
        let (_, mut shell) = shell();
        shell.set_projects_dir(Some(PathBuf::from("/proj")));
        assert_eq!(
            shell.image_path("scene"),
            Some(PathBuf::from("/proj/scene.png"))
        );
        assert_eq!(
            shell.image_path("/tmp/a.png"),
            Some(PathBuf::from("/tmp/a.png"))
        );
        assert_eq!(shell.image_path("  "), None);
    }

    #[test]
    fn enter_asks_the_application_for_the_chosen_size() {
        let (ctx, mut shell) = shell();
        shell.set_projects_dir(Some(PathBuf::from("/proj")));
        shell.open_image_dialog();
        shell.files.image.dialog.as_mut().unwrap().size = 2;
        shell.files.image.dialog.as_mut().unwrap().text = "ciel".into();
        // The dialog is accepted through its own state (the Enter key needs a focused field).
        let d = shell.files.image.dialog.take().unwrap();
        shell.files.image.size = d.size;
        shell.files.image.request = Some(ImageRequest {
            path: shell.image_path(&d.text).unwrap(),
            size: IMAGE_SIZES[d.size],
            passes: chosen(&d.passes),
        });
        frame(&ctx, &mut shell);
        let request = shell.take_image_request().expect("a request");
        assert_eq!(request.size, [7680, 4320]);
        assert_eq!(
            request.passes,
            [ImagePass::Beauty],
            "the picture alone by default"
        );
        assert_eq!(request.path, PathBuf::from("/proj/ciel.png"));
        assert_eq!(shell.take_image_request(), None, "taken once");
        // The size is remembered for the next time.
        shell.open_image_dialog();
        assert_eq!(shell.files.image.dialog.as_ref().unwrap().size, 2);
    }

    #[test]
    fn the_ticked_passes_are_asked_for_in_dialog_order_and_remembered() {
        let (ctx, mut shell) = shell();
        shell.open_image_dialog();
        let ticked = [true, true, false, false, true, true];
        shell.files.image.dialog.as_mut().unwrap().passes = ticked;
        assert_eq!(
            chosen(&ticked),
            [
                ImagePass::Beauty,
                ImagePass::Depth,
                ImagePass::Id,
                ImagePass::Ao
            ]
        );
        // The dialog keeps the choice when it is drawn again, and the next one starts from it.
        frame(&ctx, &mut shell);
        assert_eq!(shell.files.image.passes, ticked);
        shell.files.image.dialog = None;
        shell.open_image_dialog();
        assert_eq!(shell.files.image.dialog.as_ref().unwrap().passes, ticked);
    }

    #[test]
    fn progress_cancel_and_results_reach_the_status_bar() {
        let (ctx, mut shell) = shell();
        shell.set_image_progress(Some(0.4));
        frame(&ctx, &mut shell);
        assert!(!shell.take_image_cancel());
        shell.files.image.cancel = true;
        assert!(shell.take_image_cancel());
        assert!(!shell.take_image_cancel(), "taken once");

        shell.image_cancelled();
        assert_eq!(shell.files.image.progress, None);
        assert!(shell.notice.is_some());
        shell.image_failed(crate::TileFailure::Write(std::io::Error::other(
            "disk full",
        )));
        assert!(
            shell
                .edit_error
                .as_deref()
                .is_some_and(|e| e.contains("disk full"))
        );
        shell.image_exported(Path::new("/tmp/ciel.png"), [7680, 4320]);
        let notice = shell.notice.clone().unwrap();
        assert!(
            notice.contains("ciel.png") && notice.contains("7680"),
            "{notice}"
        );
        assert_eq!(shell.edit_error, None);
    }
}
