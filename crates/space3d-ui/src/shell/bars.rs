//! The top bar (workspace tabs, files, history, mode) and the status bar of the shell.

use egui::{Align, Button, Frame, Layout, Margin, RichText};

use super::Shell;
use super::tour::TourTarget;
use crate::commands::Command;
use crate::outliner::add_menu;
use crate::strings::{self, KeysText, WelcomeText};
use crate::theme;
use crate::workspace::Workspace;

impl Shell {
    pub(super) fn top_bar(&mut self, root: &mut egui::Ui) {
        let frame = Frame::new()
            .fill(theme::bg_raised())
            .inner_margin(Margin::symmetric(12, 7));
        egui::Panel::top("top_bar").frame(frame).show(root, |ui| {
            let wide = self.wide_top_bar();
            let row = |ui: &mut egui::Ui| {
                ui.label(
                    RichText::new("Space3D")
                        .strong()
                        .size(theme::scaled(16.0))
                        .color(theme::accent()),
                );
                ui.add_space(10.0);
                let file = ui
                    .menu_button(strings::menu_file(), |ui| self.file_menu(ui))
                    .response
                    .on_hover_text(strings::welcome(WelcomeText::FileMenuHint));
                self.tour.note(TourTarget::FileMenu, file.rect);
                let easy = self.is_easy();
                if !easy {
                    let mut add_requests = Vec::new();
                    let add = ui
                        .menu_button(strings::menu_add(), |ui| {
                            add_menu(ui, self.selection, &mut add_requests);
                        })
                        .response
                        .on_hover_text(strings::welcome(WelcomeText::AddMenuHint));
                    self.tour.note(TourTarget::AddMenu, add.rect);
                    for request in add_requests {
                        self.apply(request);
                    }
                }
                let settings = ui
                    .button(strings::settings_button())
                    .on_hover_text(strings::welcome(WelcomeText::SettingsHint));
                if settings.clicked() {
                    self.settings_open = true;
                }
                let help = ui.menu_button(strings::welcome(WelcomeText::HelpMenu), |ui| {
                    self.help_menu(ui);
                });
                let help = help
                    .response
                    .on_hover_text(strings::button_hint(strings::ButtonHint::Help));
                self.tour.note(TourTarget::Help, help.rect);
                let palette = ui.button(strings::keys(KeysText::PaletteButton));
                let hint = self.shortcut_text(Command::Palette).unwrap_or_default();
                self.tour.note(TourTarget::Palette, palette.rect);
                if palette.on_hover_text(hint).clicked() {
                    self.open_palette();
                }
                ui.add_space(4.0);
                let modes = ui.horizontal(|ui| self.mode_switch(ui)).response;
                self.tour.note(TourTarget::ModeSwitch, modes.rect);
                ui.add_space(4.0);
                let workspaces = if easy { &[][..] } else { &Workspace::ALL[..] };
                for &ws in workspaces {
                    let selected = self.layouts.active == ws;
                    let text = RichText::new(strings::workspace_label(ws));
                    let button = if selected {
                        Button::new(text.strong())
                            .fill(theme::accent().gamma_multiply(0.30))
                            .stroke(egui::Stroke::new(1.0, theme::accent()))
                    } else {
                        Button::new(text.color(theme::text_dim()))
                            .fill(egui::Color32::TRANSPARENT)
                            .stroke(egui::Stroke::NONE)
                    };
                    let response = ui.add(button).on_hover_text(
                        self.shortcut_text(Command::Workspace(ws))
                            .unwrap_or_default(),
                    );
                    self.tour.note(TourTarget::Workspaces, response.rect);
                    if response.clicked() {
                        self.layouts.active = ws;
                    }
                }
                if wide {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.history_buttons(ui, easy);
                    });
                }
            };
            if wide {
                ui.horizontal(row);
            } else {
                ui.horizontal_wrapped(row);
            }
            // Large text: the undo / redo / reset buttons get their own row instead of
            // running over the workspace buttons.
            if !wide {
                let easy = self.is_easy();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.history_buttons(ui, easy);
                });
            }
        });
    }

    pub(super) fn status_bar(&self, root: &mut egui::Ui) {
        let frame = Frame::new()
            .fill(theme::bg_raised())
            .inner_margin(Margin::symmetric(12, 4));
        egui::Panel::bottom("status_bar")
            .frame(frame)
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    let gpu = &self.gpu;
                    ui.label(
                        RichText::new(format!(
                            "{} · {} · {}",
                            gpu.name, gpu.backend, gpu.device_type
                        ))
                        .monospace()
                        .size(theme::scaled(12.0))
                        .color(theme::text_dim()),
                    );
                    if let Some(error) = &self.edit_error {
                        ui.label(
                            RichText::new(error)
                                .size(theme::scaled(12.0))
                                .color(theme::error()),
                        );
                    } else if let Some(percent) = self.stack_job_percent() {
                        ui.label(
                            RichText::new(strings::boolean_stack_progress(percent))
                                .size(theme::scaled(12.0))
                                .color(theme::text_dim()),
                        );
                    } else if let Some(notice) = &self.notice {
                        ui.label(
                            RichText::new(notice)
                                .size(theme::scaled(12.0))
                                .color(theme::text_dim()),
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(env!("CARGO_PKG_VERSION"))
                                .monospace()
                                .size(theme::scaled(12.0))
                                .color(theme::text_dim()),
                        );
                    });
                });
            });
    }
}
