//! The path-traced render in the shell: what the panels ask for and what the application tells
//! them back. The work (scene, tracing, denoising) is the application's.

use super::Shell;
use crate::render_panel::{RenderCommand, RenderStatus, RenderView};
use crate::render_settings::RenderSettings;
use crate::viewport::ViewportView;

impl Shell {
    /// The render settings, with the live edits of the panel (denoising changes apply to a
    /// render in progress).
    pub fn render_settings(&self) -> RenderSettings {
        self.settings.render
    }

    /// The start / cancel the user asked for, if any (call once per frame).
    pub fn take_render_command(&mut self) -> Option<RenderCommand> {
        self.render.command.take()
    }

    /// The file the user asked to save the picture in (relative names go to the projects folder,
    /// `.png` is added), if any (call once per frame). Report the outcome with
    /// [`Shell::image_exported`] / [`Shell::image_failed`].
    pub fn take_render_save(&mut self) -> Option<std::path::PathBuf> {
        let text = self.render.save.take()?;
        self.image_path(&text)
    }

    /// What the preview shows (the picture or a data pass).
    pub fn render_view(&self) -> RenderView {
        self.render.view
    }

    /// Chooses where the next render is traced (for the dev hook).
    pub fn set_render_device(&mut self, device: crate::RenderDevice) {
        self.settings.render.device = device;
    }

    /// Shows `view` in the preview (for shortcuts and the dev hook).
    pub fn set_render_view(&mut self, view: RenderView) {
        self.render.view = view;
    }

    /// Asks for a render as the Start button does (for shortcuts and the dev hook).
    pub fn request_render(&mut self) {
        self.render.command = Some(RenderCommand::Start);
    }

    /// Tells the panels how the render goes.
    pub fn set_render_status(&mut self, status: RenderStatus) {
        self.render.status = status;
    }

    /// Sets the texture showing the render and its size in pixels (`None` clears it).
    pub fn set_render_texture(&mut self, texture: Option<(egui::TextureId, [u32; 2])>) {
        self.render.texture = texture;
    }

    /// Camera of the last rendered 3D view, which the path-traced render looks through.
    pub fn viewport_view(&self) -> Option<ViewportView> {
        self.view
    }
}
