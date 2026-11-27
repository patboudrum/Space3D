//! Creating the window, the GPU surface and everything that lives with them.

use std::sync::Arc;

use egui::ViewportId;
use space3d_platform::GpuCapabilities;
use space3d_ui::Shell;
use winit::{dpi::LogicalSize, event_loop::ActiveEventLoop, window::Window};

use super::{App, Running};
use crate::{
    composite, gpu, layout_store, path_render, project_file, settings_store, user_templates,
    viewport::ViewportBridge,
};

impl App {
    pub(super) fn init(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<Running> {
        let attrs = space3d_platform::with_app_id(Window::default_attributes())
            .with_title("Space3D")
            .with_inner_size(LogicalSize::new(1440.0, 900.0))
            .with_min_inner_size(LogicalSize::new(640.0, 400.0))
            // The accessibility adapter must exist before the window is shown.
            .with_visible(false);
        let window = Arc::new(event_loop.create_window(attrs)?);
        let mut egui_state = egui_winit::State::new(
            self.ctx.clone(),
            ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        // The adapter is created while the window is hidden, then the window is shown before
        // the GPU surface exists (a hidden Wayland window never gets a redraw request).
        egui_state.init_accesskit(event_loop, &window, self.proxy.clone());
        window.set_visible(true);
        let (painter, gpu) = gpu::create_painter(event_loop, &self.ctx, &window)?;
        if let Some(side) = painter.max_texture_side() {
            egui_state.set_max_texture_side(side);
        }
        let layouts = layout_store::load();
        let saved_layouts = layouts.to_json();
        let render_state = painter
            .render_state()
            .ok_or_else(|| anyhow::anyhow!("wgpu render state missing"))?;
        let settings = settings_store::load();
        let saved_settings = settings.to_json();
        let mut shell = Shell::new(layouts, gpu);
        shell.set_settings(settings);
        shell.set_log_path(self.log_path.clone());
        shell.set_projects_dir(space3d_platform::projects_dir());
        user_templates::refresh(&mut shell);
        shell.set_native_dialogs(space3d_platform::dialog::native_dialogs_enabled());
        project_file::open_from_env(&mut shell);
        project_file::import_from_env(&mut shell);
        self.autosave.offer_recovery(&mut shell);
        let title = shell.title();
        window.set_title(&title);
        Ok(Running {
            window,
            painter,
            egui_state,
            shell,
            path: path_render::PathRender::new(
                &render_state.device,
                &render_state.queue,
                GpuCapabilities::detect(&render_state.adapter).supports_gpu_path_tracing(),
            ),
            composite: composite::Composite::new(&render_state.device, &render_state.queue),
            viewport: ViewportBridge::new(render_state),
            saved_layouts,
            saved_settings,
            title,
        })
    }
}

/// The preview view a dev hook value asks for (anything else = the image).
pub(super) fn dev_view(value: Option<&str>) -> space3d_ui::RenderView {
    use space3d_ui::RenderView;
    match value {
        Some("depth") => RenderView::Depth,
        Some("normal") => RenderView::Normal,
        Some("emission") => RenderView::Emission,
        Some("id") => RenderView::Id,
        Some("ao") => RenderView::Ao,
        _ => RenderView::Image,
    }
}
