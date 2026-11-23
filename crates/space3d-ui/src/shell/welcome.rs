//! The welcome window (first launch, then "Help → Welcome…"): what the two modes are, three tips,
//! and the choice of the mode to start in.

use egui::{Button, Context, RichText, Ui, vec2};

use super::Shell;
use super::file_util::dialog_window;
use super::session::{LANGUAGE_CHOICES, language_label};
use crate::settings::UiMode;
use crate::strings::{self, KeysText, TourText, WelcomeText};
use crate::theme;

/// Width of the window's content, in points.
const WIDTH: f32 = 460.0;

impl Shell {
    /// Opens the welcome window (the Help menu entry does the same).
    pub fn open_welcome(&mut self) {
        self.welcome_open = true;
    }

    /// Whether the welcome window is showing.
    pub fn welcome_is_open(&self) -> bool {
        self.welcome_open
    }

    /// Answers the welcome window: starts in `mode` and does not show it by itself again.
    pub fn choose_start_mode(&mut self, mode: UiMode) {
        self.settings.ui_mode = mode;
        self.close_welcome();
    }

    /// Closes the welcome window, keeping the current mode; it will not open by itself again.
    pub fn close_welcome(&mut self) {
        self.welcome_open = false;
        self.settings.onboarded = true;
    }

    /// The Help menu.
    pub(super) fn help_menu(&mut self, ui: &mut Ui) {
        if ui.button(strings::welcome(WelcomeText::Entry)).clicked() {
            self.open_welcome();
            ui.close();
        }
        if ui.button(strings::tour(TourText::Entry)).clicked() {
            self.start_tour();
            ui.close();
        }
        let shortcuts = ui
            .button(strings::keys(KeysText::HelpEntry))
            .on_hover_text(strings::keys(KeysText::HelpEntryHint));
        if shortcuts.clicked() {
            self.open_shortcuts();
            ui.close();
        }
    }

    /// The language row of the welcome window: switching applies at once, the window stays open
    /// and is not counted as answered.
    fn welcome_language(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(strings::settings_language());
            let hint = strings::welcome(WelcomeText::LanguageHint);
            for pref in LANGUAGE_CHOICES {
                let chosen = self.settings.language == pref;
                let button = ui.selectable_label(chosen, language_label(pref));
                if button.on_hover_text(&hint).clicked() && !chosen {
                    self.set_language_pref(pref);
                }
            }
        });
    }

    /// One mode of the welcome window: its name, what it is, and the button that starts in it.
    fn welcome_mode(&mut self, ui: &mut Ui, mode: UiMode) {
        let (title, body, start) = match mode {
            UiMode::Easy => (
                WelcomeText::EasyTitle,
                WelcomeText::EasyBody,
                WelcomeText::StartEasy,
            ),
            UiMode::Advanced => (
                WelcomeText::AdvancedTitle,
                WelcomeText::AdvancedBody,
                WelcomeText::StartAdvanced,
            ),
        };
        ui.group(|ui| {
            ui.set_width(WIDTH - 24.0);
            ui.label(RichText::new(strings::welcome(title)).strong());
            ui.label(RichText::new(strings::welcome(body)).color(theme::text_dim()));
            ui.add_space(4.0);
            let current = self.settings.ui_mode == mode && self.settings.onboarded;
            let button = Button::new(strings::welcome(start))
                .min_size(vec2(ui.available_width(), 28.0))
                .selected(current);
            if ui.add(button).clicked() {
                self.choose_start_mode(mode);
            }
        });
    }

    /// The welcome window.
    pub(super) fn welcome_window(&mut self, ctx: &Context) {
        if !self.welcome_open {
            return;
        }
        let mut open = true;
        dialog_window(&strings::welcome(WelcomeText::Title))
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_width(WIDTH);
                self.welcome_language(ui);
                ui.add_space(4.0);
                ui.label(strings::welcome(WelcomeText::Intro));
                ui.add_space(8.0);
                self.welcome_mode(ui, UiMode::Easy);
                self.welcome_mode(ui, UiMode::Advanced);
                ui.add_space(6.0);
                ui.label(RichText::new(strings::welcome(WelcomeText::Tips)).strong());
                for tip in [
                    WelcomeText::TipHover,
                    WelcomeText::TipUndo,
                    WelcomeText::TipTemplates,
                ] {
                    ui.label(format!("• {}", strings::welcome(tip)));
                }
                ui.add_space(4.0);
                let tour = ui
                    .button(strings::tour(TourText::Start))
                    .on_hover_text(strings::tour(TourText::StartHint));
                if tour.clicked() {
                    self.start_tour();
                }
                ui.label(
                    RichText::new(strings::welcome(WelcomeText::Change))
                        .small()
                        .color(theme::text_dim()),
                );
            });
        // The window's close button keeps the current mode.
        if !open && self.welcome_open {
            self.close_welcome();
        }
    }
}
