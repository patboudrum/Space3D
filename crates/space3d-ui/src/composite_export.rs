//! The export bar of the compositing preview: where to write the composited picture, in which
//! format, and whether to write the tracer's passes next to it. The writing itself is the
//! application's (on the compositor's thread); this is only the request.

use std::path::PathBuf;

use egui::{ComboBox, DragValue, RichText, TextEdit, Ui};
use space3d_io::{ImageFormat, ImageOptions};

use crate::strings::{self, ExportText};
use crate::theme;

/// File name proposed for the exported picture.
const DEFAULT_NAME: &str = "composite";

/// What the user asked to be written.
#[derive(Debug, Clone, PartialEq)]
pub struct CompositeExport {
    /// The file of the composited picture; the passes go next to it (`name.depth.exr`).
    pub path: PathBuf,
    /// Format and quality.
    pub options: ImageOptions,
    /// Whether to write the tracer's passes too (always floats and linear: normals, identifiers
    /// and depth stay exact).
    pub passes: bool,
}

/// State of the bar.
#[derive(Debug)]
pub(crate) struct ExportBar {
    text: String,
    pub(crate) options: ImageOptions,
    pub(crate) passes: bool,
    /// The request the button made, taken by the shell (the path is not resolved yet).
    pub(crate) asked: Option<(String, ImageOptions, bool)>,
    /// Whether the application is writing.
    pub(crate) busy: bool,
    /// Whether the passes the request wants are drawn (set by the application).
    pub(crate) passes_ready: bool,
}

impl Default for ExportBar {
    fn default() -> Self {
        Self {
            text: DEFAULT_NAME.into(),
            options: ImageOptions::default(),
            passes: false,
            asked: None,
            busy: false,
            passes_ready: false,
        }
    }
}

impl ExportBar {
    /// Draws the bar. `has_picture`: there is something to write.
    pub(crate) fn show(&mut self, ui: &mut Ui, has_picture: bool) {
        ui.horizontal_wrapped(|ui| {
            ui.label(strings::composite_export(ExportText::Path));
            ui.add(TextEdit::singleline(&mut self.text).desired_width(150.0));
            ui.label(strings::composite_export(ExportText::Format));
            ComboBox::from_id_salt("composite-export-format")
                .selected_text(strings::image_format(self.options.format))
                .show_ui(ui, |ui| {
                    for format in ImageFormat::ALL {
                        let name = strings::image_format(format);
                        ui.selectable_value(&mut self.options.format, format, name);
                    }
                });
            if self.options.format == ImageFormat::Jpeg {
                ui.label(strings::composite_export(ExportText::Quality));
                ui.add(DragValue::new(&mut self.options.quality).range(1..=100));
            }
            ui.checkbox(
                &mut self.passes,
                strings::composite_export(ExportText::Passes),
            )
            .on_hover_text(strings::composite_export(ExportText::PassesHint));
            let waiting = self.passes && !self.passes_ready;
            let ready = has_picture && !self.busy && !waiting && !self.text.trim().is_empty();
            let button = ui.add_enabled(
                ready,
                egui::Button::new(strings::composite_export(ExportText::Button)),
            );
            let hint = strings::composite_export(ExportText::Hint);
            if button
                .on_hover_text(&hint)
                .on_disabled_hover_text(&hint)
                .clicked()
            {
                self.asked = Some((self.text.clone(), self.options, self.passes));
            }
            if self.busy {
                let note = strings::composite_export(ExportText::Busy);
                ui.label(RichText::new(note).color(theme::text_dim()));
            } else if waiting {
                let note = strings::composite_export(ExportText::PassesWait);
                ui.label(RichText::new(note).color(theme::text_dim()));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ctx: &egui::Context, bar: &mut ExportBar, has_picture: bool) {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| bar.show(ui, has_picture));
        out.textures_delta.clear();
    }

    #[test]
    fn the_bar_draws_in_every_state_and_asks_for_nothing_by_itself() {
        let ctx = egui::Context::default();
        let mut bar = ExportBar::default();
        frame(&ctx, &mut bar, false);
        frame(&ctx, &mut bar, true);
        bar.options.format = ImageFormat::Jpeg;
        bar.passes = true;
        frame(&ctx, &mut bar, true);
        bar.busy = true;
        frame(&ctx, &mut bar, true);
        assert!(bar.asked.is_none());
    }
}
