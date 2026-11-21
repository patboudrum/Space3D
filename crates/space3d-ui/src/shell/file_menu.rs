//! The "File" menu.

use egui::Button;

use super::Shell;
use super::files::{Guarded, PathMode};
use crate::strings::{self, WelcomeText};

impl Shell {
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
        if ui
            .button(strings::template_text(strings::TemplateText::Menu))
            .clicked()
        {
            self.open_template_gallery();
            ui.close();
        }
        ui.separator();
        let entry = ui
            .button(strings::file_import())
            .on_hover_text(strings::welcome(WelcomeText::ImportHint));
        if entry.clicked() {
            self.open_path_dialog(PathMode::Import);
            ui.close();
        }
        let entry = ui
            .button(strings::file_export())
            .on_hover_text(strings::welcome(WelcomeText::ExportHint));
        if entry.clicked() {
            self.open_path_dialog(PathMode::Export);
            ui.close();
        }
        ui.separator();
        let entry = ui
            .button(strings::image_menu())
            .on_hover_text(strings::welcome(WelcomeText::ImageHint));
        if entry.clicked() {
            self.open_image_dialog();
            ui.close();
        }
    }
}
