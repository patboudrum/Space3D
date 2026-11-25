//! Session-level features of the shell: settings window, crash recovery, quit confirmation.

use egui::{ComboBox, DragValue, Key, Modifiers};
use space3d_core::Scene;
use space3d_i18n::{Language, LanguagePref};

use super::{Shell, file_util::dialog_window};
use crate::appearance::{Appearance, TEXT_SCALE_RANGE};
use crate::settings::{AUTOSAVE_MINUTES, Settings};
use crate::strings::{self, AccessText, access};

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

    /// Switches the interface language now (settings window and welcome window). Unlike
    /// [`Shell::set_settings`] it leaves the welcome window as it is.
    pub fn set_language_pref(&mut self, pref: LanguagePref) {
        self.settings.language = pref;
        space3d_i18n::set_language(pref.resolve());
    }

    /// Sends the text size and contrast of the settings to egui when they changed.
    pub(super) fn sync_appearance(&mut self, ctx: &egui::Context) {
        let look = self
            .settings
            .appearance
            .clamped()
            .resolved(ctx.system_theme());
        if self.applied_look != Some(look) {
            crate::apply_appearance(ctx, look);
            self.layouts.fit_text_scale(look.text_scale);
            self.applied_look = Some(look);
        }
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
                    ComboBox::from_id_salt("language")
                        .selected_text(language_label(settings.language))
                        .show_ui(ui, |ui| {
                            for pref in LANGUAGE_CHOICES {
                                ui.selectable_value(
                                    &mut settings.language,
                                    pref,
                                    language_label(pref),
                                );
                            }
                        });
                });
                ui.checkbox(&mut settings.autosave, strings::settings_autosave())
                    .on_hover_text(strings::button_hint(strings::ButtonHint::Autosave));
                ui.add_enabled_ui(settings.autosave, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(strings::settings_autosave_minutes());
                        ui.add(
                            DragValue::new(&mut settings.autosave_minutes).range(AUTOSAVE_MINUTES),
                        );
                    });
                });
                ui.add_space(4.0);
                access_section(ui, &mut settings.appearance);
                ui.add_space(4.0);
                self.keymap_section(ui, &mut settings.keymap);
                ui.add_space(8.0);
                let close = ui
                    .button(strings::button_close())
                    .on_hover_text(strings::button_hint(strings::ButtonHint::Close));
                if close.clicked() {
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

/// The language choices, in the order they are listed.
pub(super) const LANGUAGE_CHOICES: [LanguagePref; 3] =
    [LanguagePref::Auto, LanguagePref::Fr, LanguagePref::En];

/// Name of a language choice: a language is always named in itself, so it can be found whatever
/// language is showing.
pub(super) fn language_label(pref: LanguagePref) -> String {
    match pref {
        LanguagePref::Auto => strings::language_auto(),
        LanguagePref::Fr => Language::Fr.native_name().to_owned(),
        LanguagePref::En => Language::En.native_name().to_owned(),
    }
}

/// The accessibility part of the settings: text size and high contrast.
fn access_section(ui: &mut egui::Ui, look: &mut Appearance) {
    ui.separator();
    ui.heading(access(AccessText::Section));
    ui.horizontal(|ui| {
        ui.label(access(AccessText::TextSize))
            .on_hover_text(access(AccessText::TextSizeHint));
        ui.spacing_mut().slider_width = crate::theme::scaled(140.0);
        let range = *TEXT_SCALE_RANGE.start() * 100.0..=*TEXT_SCALE_RANGE.end() * 100.0;
        let mut percent = (look.text_scale * 100.0).round();
        let slider = ui
            .add(
                egui::Slider::new(&mut percent, range)
                    .step_by(5.0)
                    .custom_formatter(|v, _| strings::text_size_value(v as u32)),
            )
            .on_hover_text(access(AccessText::TextSizeHint));
        // Applied when released (a text that grows under the slider would move it away).
        if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
            look.text_scale = percent / 100.0;
        }
    });
    ui.checkbox(&mut look.high_contrast, access(AccessText::HighContrast))
        .on_hover_text(access(AccessText::HighContrastHint));
    ui.checkbox(&mut look.follow_system, access(AccessText::FollowSystem))
        .on_hover_text(access(AccessText::FollowSystemHint));
    ui.add_enabled(
        !look.follow_system,
        egui::Checkbox::new(&mut look.light, access(AccessText::LightTheme)),
    )
    .on_hover_text(access(AccessText::LightThemeHint));
    if *look != Appearance::default() && ui.small_button(access(AccessText::Reset)).clicked() {
        *look = Appearance::default();
    }
    ui.separator();
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
