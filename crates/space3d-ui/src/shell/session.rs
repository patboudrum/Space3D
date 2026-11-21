//! Session-level features of the shell: settings window, crash recovery, quit confirmation.

use egui::{ComboBox, DragValue, Key, Modifiers};
use space3d_core::Scene;
use space3d_i18n::{Language, LanguagePref};

use super::{Shell, file_util::dialog_window};
use crate::settings::{AUTOSAVE_MINUTES, Settings};
use crate::strings;

impl Shell {
    /// The current settings, for persistence.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Installs settings (loaded at startup) and applies the language.
    pub fn set_settings(&mut self, settings: Settings) {
        space3d_i18n::set_language(settings.language.resolve());
        // A first launch (or a settings file from before the welcome window) opens the welcome.
        self.welcome_open = !settings.onboarded;
        self.settings = settings;
    }

    /// Where the log file is, for the log panel.
    pub fn set_log_path(&mut self, path: Option<std::path::PathBuf>) {
        self.log_path = path;
    }

    /// Marks the project as modified by a change that did not go through the command system.
    pub fn mark_modified(&mut self) {
        self.files.mark_dirty();
    }

    /// Offers to restore a project autosaved by a session that did not end cleanly.
    pub fn offer_recovery(&mut self, scene: Scene) {
        self.recovery = Some(scene);
    }

    /// `true` while the recovery question is unanswered (the autosave file must be kept).
    pub fn recovery_pending(&self) -> bool {
        self.recovery.is_some()
    }

    /// The window was asked to close. Returns `true` if it can close now; otherwise a
    /// confirmation is showing and [`Shell::take_quit`] reports the answer.
    pub fn request_quit(&mut self) -> bool {
        self.begin_quit()
    }

    /// `true` once, after the user agreed to discard their changes and quit.
    pub fn take_quit(&mut self) -> bool {
        std::mem::take(&mut self.files.quit)
    }

    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }
        let mut open = true;
        let mut settings = self.settings.clone();
        dialog_window(&strings::settings_title())
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(strings::settings_language());
                    let label = |pref| match pref {
                        LanguagePref::Auto => strings::language_auto(),
                        LanguagePref::Fr => Language::Fr.native_name().to_owned(),
                        LanguagePref::En => Language::En.native_name().to_owned(),
                    };
                    ComboBox::from_id_salt("language")
                        .selected_text(label(settings.language))
                        .show_ui(ui, |ui| {
                            for pref in [LanguagePref::Auto, LanguagePref::Fr, LanguagePref::En] {
                                ui.selectable_value(&mut settings.language, pref, label(pref));
                            }
                        });
                });
                ui.checkbox(&mut settings.autosave, strings::settings_autosave());
                ui.add_enabled_ui(settings.autosave, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(strings::settings_autosave_minutes());
                        ui.add(
                            DragValue::new(&mut settings.autosave_minutes).range(AUTOSAVE_MINUTES),
                        );
                    });
                });
                ui.add_space(4.0);
                self.keymap_section(ui, &mut settings.keymap);
                ui.add_space(8.0);
                if ui.button(strings::button_close()).clicked() {
                    self.settings_open = false;
                }
            });
        if !open || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.settings_open = false;
        }
        if settings != self.settings {
            self.set_settings(settings);
        }
    }

    pub(super) fn recovery_dialog(&mut self, ctx: &egui::Context) {
        if self.recovery.is_none() {
            return;
        }
        let (mut restore, mut ignore) = (false, false);
        dialog_window(&strings::recovery_title()).show(ctx, |ui| {
            ui.label(strings::recovery_body());
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                restore = ui.button(strings::recovery_restore()).clicked();
                ignore = ui.button(strings::recovery_ignore()).clicked();
            });
        });
        if restore && let Some(scene) = self.recovery.take() {
            self.install(scene, None);
            self.files.mark_dirty(); // not saved anywhere yet
        } else if ignore {
            self.recovery = None;
        }
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
