//! The "Render settings" and "Render preview" panels: what the user asks of the path tracer and
//! the picture it has drawn so far. The tracer itself lives in the application; the panels only
//! report requests ([`RenderCommand`]) and show what they are told ([`RenderStatus`]).

use egui::{
    Align, Button, ComboBox, DragValue, Layout, ProgressBar, RichText, TextEdit, TextureId, Ui,
    Vec2,
};

use crate::render_failure::RenderFailure;
use crate::render_settings::{
    ATROUS_SAMPLES, DenoiseMode, OidnDevice, RENDER_SAMPLES, RENDER_SIZES, RenderDevice,
    RenderSettings,
};
use crate::strings::{self, RenderText};
use crate::theme;

/// File name proposed for the saved picture.
const DEFAULT_SAVE_NAME: &str = "render.png";

/// What the user asked for in the settings panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderCommand {
    /// Render the scene with the current settings.
    Start,
    /// Stop the render in progress (the picture drawn so far stays).
    Cancel,
}

/// The filter that cleaned the picture on show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderFilter {
    /// Intel OIDN.
    Oidn,
    /// The built-in à-trous filter.
    ATrous,
}

/// Something the processor's tracer leaves out of the scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderLimit {
    /// Planets and their rings.
    Planets,
    /// Stars.
    Stars,
    /// The fog.
    Fog,
    /// Local volumes.
    Volumes,
    /// The world's nebula.
    Nebula,
    /// Clear coat, hull layers, checker and emission patterns.
    SurfaceLayers,
}

impl RenderLimit {
    /// Every limit.
    #[cfg(test)]
    pub(crate) const ALL: [RenderLimit; 6] = [
        Self::Planets,
        Self::Stars,
        Self::Fog,
        Self::Volumes,
        Self::Nebula,
        Self::SurfaceLayers,
    ];
}

/// What the preview shows: the picture or one of the tracer's data passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RenderView {
    /// The path-traced picture.
    #[default]
    Image,
    /// Distance along the camera's axis.
    Depth,
    /// Surface normal in world space.
    Normal,
    /// Light the surfaces emit.
    Emission,
    /// Scene node seen at each pixel (node number + 1), one colour each.
    Id,
    /// Traced ambient occlusion.
    Ao,
}

impl RenderView {
    /// Every view, in the order of the list.
    pub const ALL: [RenderView; 6] = [
        Self::Image,
        Self::Depth,
        Self::Normal,
        Self::Emission,
        Self::Id,
        Self::Ao,
    ];
}

/// What the application tells the panels about the render.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RenderStatus {
    /// A render is in progress.
    pub running: bool,
    /// The scene's structures are being built (no sample yet).
    pub preparing: bool,
    /// Share of the work done, `0..=1` (finer than the samples: one tile-sample at a time).
    pub progress: f32,
    /// The render is traced by the processor.
    pub on_cpu: bool,
    /// What the processor's tracer leaves out of this scene.
    pub limits: Vec<RenderLimit>,
    /// Complete samples per pixel drawn so far.
    pub samples: u32,
    /// Samples per pixel the render will draw.
    pub total: u32,
    /// The filter and device behind the picture on show (`None` = the raw samples).
    pub filter: Option<(RenderFilter, Option<String>)>,
    /// Why the last render could not run.
    pub error: Option<RenderFailure>,
}

/// State of both panels.
#[derive(Debug, Default)]
pub struct RenderPanel {
    pub(crate) command: Option<RenderCommand>,
    pub(crate) status: RenderStatus,
    pub(crate) texture: Option<(TextureId, [u32; 2])>,
    pub(crate) view: RenderView,
    /// The file name typed for saving the picture.
    pub(crate) save_text: String,
    /// The name to save the picture under, asked by the button (taken by the shell).
    pub(crate) save: Option<String>,
}

impl RenderPanel {
    /// The settings and the start / cancel button.
    pub(crate) fn show_settings(&mut self, ui: &mut Ui, settings: &mut RenderSettings) {
        let running = self.status.running;
        ui.add_space(6.0);
        ui.add_enabled_ui(!running, |ui| {
            ui.horizontal(|ui| {
                ui.label(strings::render(RenderText::Size));
                let [w, h] = settings.size;
                ComboBox::from_id_salt("render-size")
                    .selected_text(format!("{w} × {h}"))
                    .show_ui(ui, |ui| {
                        for size in RENDER_SIZES {
                            let label = format!("{} × {}", size[0], size[1]);
                            ui.selectable_value(&mut settings.size, size, label);
                        }
                    });
            });
            ui.horizontal(|ui| {
                ui.label(strings::render(RenderText::Samples))
                    .on_hover_text(strings::render(RenderText::SamplesHint));
                ui.add(DragValue::new(&mut settings.samples).range(RENDER_SAMPLES));
            });
        });
        ui.add_enabled_ui(!running, |ui| {
            ui.horizontal(|ui| {
                ui.label(strings::render(RenderText::Device))
                    .on_hover_text(strings::render(RenderText::DeviceHint));
                ComboBox::from_id_salt("render-device")
                    .selected_text(strings::render_device(settings.device))
                    .show_ui(ui, |ui| {
                        for device in RenderDevice::ALL {
                            ui.selectable_value(
                                &mut settings.device,
                                device,
                                strings::render_device(device),
                            );
                        }
                    });
            });
        });
        ui.horizontal(|ui| {
            ui.label(strings::render(RenderText::Denoise))
                .on_hover_text(strings::render(RenderText::DenoiseHint));
            ComboBox::from_id_salt("render-denoise")
                .selected_text(strings::denoise_mode(settings.denoise))
                .show_ui(ui, |ui| {
                    for mode in DenoiseMode::ALL {
                        ui.selectable_value(
                            &mut settings.denoise,
                            mode,
                            strings::denoise_mode(mode),
                        );
                    }
                });
        });
        let oidn = matches!(settings.denoise, DenoiseMode::Auto | DenoiseMode::Oidn);
        ui.add_enabled_ui(oidn, |ui| {
            ui.horizontal(|ui| {
                ui.label(strings::render(RenderText::OidnDevice))
                    .on_hover_text(strings::render(RenderText::OidnDeviceHint));
                ComboBox::from_id_salt("render-oidn-device")
                    .selected_text(strings::oidn_device(settings.oidn_device))
                    .show_ui(ui, |ui| {
                        for device in OidnDevice::ALL {
                            ui.selectable_value(
                                &mut settings.oidn_device,
                                device,
                                strings::oidn_device(device),
                            );
                        }
                    });
            });
        });
        let filtered = matches!(settings.denoise, DenoiseMode::Auto | DenoiseMode::ATrous);
        ui.add_enabled_ui(filtered, |ui| {
            ui.horizontal(|ui| {
                ui.label(strings::render(RenderText::ATrousSamples))
                    .on_hover_text(strings::render(RenderText::ATrousSamplesHint));
                ui.add(DragValue::new(&mut settings.atrous_samples).range(ATROUS_SAMPLES));
            });
        });
        ui.add_space(8.0);
        let (label, command, hint) = if running {
            (
                RenderText::Cancel,
                RenderCommand::Cancel,
                strings::ButtonHint::CancelRender,
            )
        } else {
            (
                RenderText::Start,
                RenderCommand::Start,
                strings::ButtonHint::StartRender,
            )
        };
        let button = ui
            .add(Button::new(strings::render(label)))
            .on_hover_text(strings::button_hint(hint));
        if button.clicked() {
            self.command = Some(command);
        }
        self.progress(ui);
        *settings = settings.clamped();
    }

    fn progress(&self, ui: &mut Ui) {
        let s = &self.status;
        ui.add_space(8.0);
        if let Some(error) = &s.error {
            ui.label(RichText::new(strings::render_failed(error)).color(theme::error()));
        } else if s.preparing {
            ui.add(
                ProgressBar::new(0.0)
                    .animate(true)
                    .text(strings::render(RenderText::Preparing)),
            );
        } else if s.total == 0 {
            ui.label(RichText::new(strings::render(RenderText::Idle)).color(theme::text_dim()));
        } else {
            let share = s.progress.clamp(0.0, 1.0);
            let text = strings::render_progress(s.samples, s.total, (share * 100.0) as u32);
            ui.add(ProgressBar::new(share).text(text));
            if s.on_cpu {
                ui.label(
                    RichText::new(strings::render(RenderText::OnCpu)).color(theme::text_dim()),
                );
            }
            for limit in &s.limits {
                let warning = strings::render_limit(*limit);
                ui.label(RichText::new(warning).color(theme::warning()));
            }
            let shown = match &s.filter {
                Some((RenderFilter::Oidn, device)) => {
                    strings::render_shown("OIDN", device.as_deref())
                }
                Some((RenderFilter::ATrous, _)) => {
                    strings::render_shown(&strings::render_atrous_name(), None)
                }
                None => strings::render(RenderText::Raw),
            };
            ui.label(RichText::new(shown).color(theme::text_dim()));
        }
    }

    /// The picture, fitted to the panel, under the choice of what to show.
    pub(crate) fn show_preview(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(strings::render(RenderText::View))
                .on_hover_text(strings::render(RenderText::ViewHint));
            for view in RenderView::ALL {
                ui.selectable_value(&mut self.view, view, strings::render_view(view));
            }
        });
        if self.texture.is_some() {
            ui.horizontal(|ui| {
                if self.save_text.is_empty() {
                    self.save_text = DEFAULT_SAVE_NAME.into();
                }
                ui.label(strings::render(RenderText::SavePath));
                ui.add(TextEdit::singleline(&mut self.save_text).desired_width(180.0));
                let button = ui.button(strings::render(RenderText::Save));
                if button
                    .on_hover_text(strings::render(RenderText::SaveHint))
                    .clicked()
                {
                    self.save = Some(self.save_text.clone());
                }
            });
        }
        let Some((texture, [w, h])) = self.texture else {
            ui.vertical_centered(|ui| {
                ui.add_space((ui.available_height() * 0.4).max(0.0));
                let hint = strings::render(RenderText::Empty);
                ui.label(RichText::new(hint).color(theme::text_dim()).italics());
            });
            return;
        };
        let avail = ui.available_size();
        let scale = (avail.x / w as f32).min(avail.y / h as f32).max(0.01);
        let size = Vec2::new(w as f32, h as f32) * scale;
        ui.with_layout(Layout::top_down(Align::Center), |ui| {
            ui.add_space(((avail.y - size.y) * 0.5).max(0.0));
            ui.image((texture, size));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ctx: &egui::Context, panel: &mut RenderPanel, settings: &mut RenderSettings) {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            panel.show_settings(ui, settings);
            panel.show_preview(ui);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn the_panels_draw_in_every_state_and_keep_settings_in_range() {
        let ctx = egui::Context::default();
        let texture = ctx.load_texture(
            "t",
            egui::ColorImage::filled([64, 36], egui::Color32::GRAY),
            egui::TextureOptions::LINEAR,
        );
        let mut panel = RenderPanel::default();
        let mut settings = RenderSettings {
            samples: 0,
            atrous_samples: 99_999,
            ..RenderSettings::default()
        };
        frame(&ctx, &mut panel, &mut settings);
        assert_eq!((settings.samples, settings.atrous_samples), (1, 256));
        assert_eq!(panel.command, None, "nothing asked without a click");
        for status in [
            RenderStatus {
                running: true,
                samples: 3,
                total: 8,
                ..RenderStatus::default()
            },
            RenderStatus {
                samples: 8,
                total: 8,
                filter: Some((RenderFilter::Oidn, Some("CPU".into()))),
                ..RenderStatus::default()
            },
            RenderStatus {
                preparing: true,
                running: true,
                total: 8,
                ..RenderStatus::default()
            },
            RenderStatus {
                running: true,
                on_cpu: true,
                progress: 0.4,
                total: 8,
                limits: RenderLimit::ALL.to_vec(),
                ..RenderStatus::default()
            },
            RenderStatus {
                error: Some(RenderFailure::Crashed),
                ..RenderStatus::default()
            },
        ] {
            panel.status = status;
            panel.texture = Some((texture.id(), [64, 36]));
            frame(&ctx, &mut panel, &mut settings);
        }
    }
}
