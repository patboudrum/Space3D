//! The "File" menu.

use egui::Button;

use super::Shell;
use super::files::PathMode;
use crate::commands::Command;
use crate::strings::{self, WelcomeText};

impl Shell {
    /// Content of the "File" menu.
    pub(super) fn file_menu(&mut self, ui: &mut egui::Ui) {
        let entries = [
            (strings::file_new(), Command::New),
            (strings::file_open(), Command::Open),
            (strings::file_save(), Command::Save),
            (strings::file_save_as(), Command::SaveAs),
        ];
        for (label, command) in entries {
            let shortcut = self.shortcut_text(command).unwrap_or_default();
            if ui.add(Button::new(label).shortcut_text(shortcut)).clicked() {
                self.run_command(command);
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
        if ui
            .button(strings::template_text(strings::TemplateText::SaveMenu))
            .clicked()
        {
            self.open_save_template();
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
