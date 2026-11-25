//! The Log panel: the end of the log file, followed live.
//!
//! Only the last [`TAIL_BYTES`] of the file are read, and only when its size or modification
//! time changed (checked at most twice a second), so a log of any size costs the same.

use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
    time::{Duration, SystemTime},
};

use egui::{Align, Button, Label, RichText, ScrollArea, TextStyle, TextWrapMode, Ui};
use space3d_i18n::t;

use crate::{strings, theme};

/// How much of the end of the file is read.
const TAIL_BYTES: u64 = 64 * 1024;
/// How many lines are kept (the newest ones).
const MAX_LINES: usize = 500;
/// Minimum time between two looks at the file.
const CHECK_EVERY: Duration = Duration::from_millis(500);

/// How serious a log line is, for its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Level {
    Error,
    Warn,
    Other,
}

/// Reads the last [`TAIL_BYTES`] of `path` as lines (a first line cut in the middle is dropped).
pub(crate) fn read_tail(path: &Path) -> std::io::Result<Vec<String>> {
    let mut file = File::open(path)?;
    let len = file.metadata()?.len();
    let start = len.saturating_sub(TAIL_BYTES);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::with_capacity((len - start) as usize);
    file.take(TAIL_BYTES).read_to_end(&mut bytes)?;
    Ok(tail_lines(&bytes, start > 0))
}

/// Splits `bytes` into lines, keeping the newest [`MAX_LINES`]. `cut` tells that the bytes begin
/// in the middle of the file: their first line is then incomplete and dropped.
pub(crate) fn tail_lines(bytes: &[u8], cut: bool) -> Vec<String> {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = text.lines();
    if cut {
        lines.next();
    }
    let all: Vec<&str> = lines.collect();
    let skip = all.len().saturating_sub(MAX_LINES);
    all[skip..].iter().map(|line| (*line).to_owned()).collect()
}

/// Level of a line written by `tracing_subscriber`: `<time>  WARN <target>: <message>`.
pub(crate) fn level(line: &str) -> Level {
    match line.split_whitespace().nth(1) {
        Some("ERROR") => Level::Error,
        Some("WARN") => Level::Warn,
        _ => Level::Other,
    }
}

/// What the panel knows about the file.
#[derive(Default)]
pub(crate) struct LogPanel {
    lines: Vec<String>,
    /// Size and modification time when the file was last read.
    stamp: Option<(u64, Option<SystemTime>)>,
    /// Time (egui clock) of the last look at the file.
    checked_at: Option<f64>,
    /// Why the file could not be read, when it could not.
    problem: Option<String>,
}

impl LogPanel {
    /// Looks at the file again if it is time and it changed.
    pub(crate) fn refresh(&mut self, path: &Path, now: f64) {
        if self
            .checked_at
            .is_some_and(|at| now - at < CHECK_EVERY.as_secs_f64())
        {
            return;
        }
        self.checked_at = Some(now);
        let stamp = std::fs::metadata(path)
            .map(|m| (m.len(), m.modified().ok()))
            .map_err(|err| err.to_string());
        let stamp = match stamp {
            Ok(stamp) => stamp,
            Err(err) => {
                self.problem = Some(err);
                self.stamp = None;
                return;
            }
        };
        if self.stamp == Some(stamp) && self.problem.is_none() {
            return;
        }
        match read_tail(path) {
            Ok(lines) => {
                self.lines = lines;
                self.problem = None;
                self.stamp = Some(stamp);
            }
            Err(err) => self.problem = Some(err.to_string()),
        }
    }

    /// The lines on show (the newest last).
    #[cfg(test)]
    pub(crate) fn lines(&self) -> &[String] {
        &self.lines
    }

    /// Draws the panel. Without a log file, only says so.
    pub(crate) fn show(&mut self, ui: &mut Ui, path: Option<&Path>) {
        let Some(path) = path else {
            hint(ui, &strings::log_hint(None));
            return;
        };
        let now = ui.input(|i| i.time);
        self.refresh(path, now);
        // The file can grow while nobody touches the window.
        ui.ctx().request_repaint_after(CHECK_EVERY);

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(strings::log_hint(Some(path)))
                    .small()
                    .color(theme::text_dim()),
            );
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                let copy = ui
                    .add_enabled(!self.lines.is_empty(), Button::new(t("log-copy")))
                    .on_hover_text(t("log-copy-hint"));
                if copy.clicked() {
                    ui.ctx().copy_text(self.lines.join("\n"));
                }
            });
        });
        if let Some(problem) = &self.problem {
            ui.colored_label(theme::error(), strings::log_unreadable(problem));
        }
        if self.lines.is_empty() && self.problem.is_none() {
            hint(ui, &t("log-empty"));
            return;
        }
        let height = ui.text_style_height(&TextStyle::Monospace);
        ScrollArea::both()
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show_rows(ui, height, self.lines.len(), |ui, rows| {
                for line in &self.lines[rows] {
                    let color = match level(line) {
                        Level::Error => theme::error(),
                        Level::Warn => theme::warning(),
                        Level::Other => theme::text(),
                    };
                    ui.add(
                        Label::new(RichText::new(line).monospace().color(color))
                            .wrap_mode(TextWrapMode::Extend),
                    );
                }
            });
    }
}

fn hint(ui: &mut Ui, text: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space((ui.available_height() * 0.4).max(0.0));
        ui.label(RichText::new(text).color(theme::text_dim()).italics());
    });
}

#[cfg(test)]
#[path = "log_panel_tests.rs"]
mod tests;
