//! The undo / redo / reset-layout buttons of the top bar.

use egui::{Button, Ui};

use super::Shell;
use super::tour::TourTarget;
use crate::commands::Command;
use crate::strings::{self, WelcomeText};

/// Text scale above which the top bar is laid out on two rows.
const TWO_ROWS_FROM: f32 = 1.2;

impl Shell {
    /// `true` when the top bar fits on one row at the current text size.
    pub(super) fn wide_top_bar(&self) -> bool {
        self.settings.appearance.clamped().text_scale <= TWO_ROWS_FROM
    }

    /// Right-to-left: reset layout (Advanced only), redo, undo.
    pub(super) fn history_buttons(&mut self, ui: &mut Ui, easy: bool) {
        let reset = (!easy).then(|| {
            ui.button(strings::reset_layout())
                .on_hover_text(strings::welcome(WelcomeText::ResetLayoutHint))
        });
        if reset.as_ref().is_some_and(|r| r.clicked()) {
            self.layouts.reset(self.layouts.active);
        }
        ui.add_space(8.0);
        let hint = strings::history_hint(
            &strings::redo(),
            self.history.redo_label(),
            &self.shortcut_text(Command::Redo).unwrap_or_default(),
        );
        let redo = ui.add_enabled(self.history.redo_len() > 0, Button::new(strings::redo()));
        self.tour.note(TourTarget::History, redo.rect);
        if redo
            .on_hover_text(&hint)
            .on_disabled_hover_text(&hint)
            .clicked()
        {
            self.redo();
        }
        let hint = strings::history_hint(
            &strings::undo(),
            self.history.undo_label(),
            &self.shortcut_text(Command::Undo).unwrap_or_default(),
        );
        let undo = ui.add_enabled(self.history.undo_len() > 0, Button::new(strings::undo()));
        self.tour.note(TourTarget::History, undo.rect);
        if undo
            .on_hover_text(&hint)
            .on_disabled_hover_text(&hint)
            .clicked()
        {
            self.undo();
        }
    }
}
