//! The command palette: a search box over every command, opened by a shortcut or the top bar.

use egui::{
    Align, Align2, Button, Context, Key, Layout, Modifiers, RichText, ScrollArea, TextEdit, Ui,
    Window,
};

use super::Shell;
use crate::commands::{Command, match_score};
use crate::strings::{self, KeysText};
use crate::theme;

/// Width of the palette, in points.
const WIDTH: f32 = 480.0;

/// State of the palette window.
#[derive(Debug, Default)]
pub(super) struct Palette {
    /// Whether the window is showing.
    pub open: bool,
    /// What the user typed.
    pub query: String,
    /// Row to run on Enter.
    selected: usize,
    /// The search box takes the keyboard on the first frame.
    fresh: bool,
}

impl Shell {
    /// Opens the palette with an empty search.
    pub fn open_palette(&mut self) {
        self.palette = Palette {
            open: true,
            fresh: true,
            ..Palette::default()
        };
    }

    /// Whether the palette is showing.
    pub fn palette_is_open(&self) -> bool {
        self.palette.open
    }

    /// Sets the search text (the dev hook and the tests type this way).
    pub fn set_palette_query(&mut self, query: &str) {
        self.palette.query = query.to_owned();
        self.palette.selected = 0;
    }

    /// The commands the palette lists for `query`, best match first.
    pub fn palette_matches(&self, query: &str) -> Vec<Command> {
        let mut scored: Vec<_> = Command::ALL
            .into_iter()
            .filter(|&c| self.command_enabled(c))
            .enumerate()
            .filter_map(|(i, c)| {
                let score = match_score(query, &strings::command_name(c))?;
                Some((std::cmp::Reverse(score), i, c))
            })
            .collect();
        scored.sort_by_key(|&(score, i, _)| (score, i));
        scored.into_iter().map(|(_, _, c)| c).collect()
    }

    /// Runs the `n`-th row of the list the current search gives, and closes the palette.
    pub fn palette_run(&mut self, n: usize) -> bool {
        let list = self.palette_matches(&self.palette.query);
        self.palette.open = false;
        list.get(n).is_some_and(|&c| self.run_command(c))
    }

    /// Draws the palette.
    pub(super) fn palette_window(&mut self, ctx: &Context) {
        if !self.palette.open {
            return;
        }
        let toggle = self.settings.keymap.shortcut(Command::Palette);
        let (down, up, enter, escape, toggled) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::NONE, Key::Escape),
                toggle.is_some_and(|s| i.consume_shortcut(&s)),
            )
        });
        if escape || toggled {
            self.palette.open = false;
            return;
        }
        let mut clicked = None;
        let mut moved = false;
        Window::new(strings::keys(KeysText::PaletteTitle))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_TOP, [0.0, 80.0])
            .default_width(WIDTH)
            .show(ctx, |ui| {
                let edit = TextEdit::singleline(&mut self.palette.query)
                    .hint_text(strings::keys(KeysText::PaletteHint))
                    .desired_width(f32::INFINITY);
                let edit = ui.add(edit);
                if std::mem::take(&mut self.palette.fresh) {
                    edit.request_focus();
                }
                if edit.changed() {
                    self.palette.selected = 0;
                }
                let list = self.palette_matches(&self.palette.query);
                let last = list.len().saturating_sub(1);
                if down {
                    self.palette.selected = (self.palette.selected + 1).min(last);
                    moved = true;
                }
                if up {
                    self.palette.selected = self.palette.selected.saturating_sub(1);
                    moved = true;
                }
                self.palette.selected = self.palette.selected.min(last);
                if enter {
                    clicked = Some(self.palette.selected);
                }
                ui.add_space(4.0);
                if list.is_empty() {
                    ui.label(
                        RichText::new(strings::keys(KeysText::PaletteEmpty))
                            .color(theme::text_dim()),
                    );
                }
                ScrollArea::vertical()
                    .max_height(320.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.with_layout(Layout::top_down_justified(Align::LEFT), |ui| {
                            for (row, &command) in list.iter().enumerate() {
                                if self.palette_row(ui, row, command, moved) {
                                    clicked = Some(row);
                                }
                            }
                        });
                    });
            });
        if let Some(row) = clicked {
            self.palette_run(row);
        }
    }

    /// One row: the name, and its shortcut on the right. `true` when clicked.
    fn palette_row(&self, ui: &mut Ui, row: usize, command: Command, follow: bool) -> bool {
        let selected = row == self.palette.selected;
        let mut button = Button::selectable(selected, strings::command_name(command));
        if let Some(text) = self.shortcut_text(command) {
            button = button.shortcut_text(text);
        }
        let response = ui.add(button);
        if selected && follow {
            response.scroll_to_me(None);
        }
        response.clicked()
    }
}
