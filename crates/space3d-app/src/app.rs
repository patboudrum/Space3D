//! Application handler: window lifecycle, event routing and the egui frame loop.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use egui::ViewportId;
use egui_wgpu::winit::Painter;
use space3d_ui::{Shell, Workspace};
use winit::{
    event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy},
    window::Window,
};

use crate::{
    access::AppEvent, autosave::Autosave, composite, image_export, layout_store, path_render,
    project_file, screenshot::Screenshot, settings_store, viewport::ViewportBridge,
};

mod handler;
mod init;
use init::dev_view;

/// Everything that exists once the window is created.
struct Running {
    window: Arc<Window>,
    painter: Painter,
    egui_state: egui_winit::State,
    shell: Shell,
    viewport: ViewportBridge,
    /// The path-traced render of the Render workspace.
    path: path_render::PathRender,
    composite: composite::Composite,
    /// JSON of the layouts last written to disk (skip redundant saves).
    saved_layouts: String,
    /// JSON of the settings last written to disk.
    saved_settings: String,
    /// Window title last sent to the OS (project name changes are mirrored there).
    title: String,
}

impl Running {
    /// Writes the dock layouts to disk if they changed since the last save.
    fn persist_layouts(&mut self) {
        let json = self.shell.layouts().to_json();
        if json != self.saved_layouts && layout_store::save(&json) {
            self.saved_layouts = json;
        }
    }

    /// Writes the settings to disk if they changed since the last save.
    fn persist_settings(&mut self) {
        let json = self.shell.settings().to_json();
        if json != self.saved_settings && settings_store::save(self.shell.settings()) {
            self.saved_settings = json;
        }
    }
}

/// The Space3D application; owns the egui context and, once resumed, the window and GPU state.
pub struct App {
    ctx: egui::Context,
    running: Option<Running>,
    /// Stop after this many frames (smoke tests): `SPACE3D_EXIT_AFTER_FRAMES`.
    exit_after_frames: Option<u64>,
    /// Dev screenshot request: `SPACE3D_SCREENSHOT`.
    screenshot: Option<Screenshot>,
    autosave: Autosave,
    /// Dev image export request: `SPACE3D_EXPORT_IMAGE`.
    dev_export: image_export::DevExport,
    /// Dev hook `SPACE3D_DEV_RENDER`: open the Render workspace, start a render, and take the
    /// screenshot (`SPACE3D_SCREENSHOT`) once it is over.
    dev_render: bool,
    /// Dev hook `SPACE3D_DEV_EASY` (see [`crate::dev_easy`]).
    dev_easy: crate::dev_easy::DevEasy,
    /// Dev hook `SPACE3D_DEV_COMPOSITE` (see [`composite::DevHook`]).
    dev_composite: composite::DevHook,
    /// What the dev render's preview shows (`SPACE3D_DEV_RENDER=depth|normal|emission|id|ao`).
    dev_view: space3d_ui::RenderView,
    /// Frames the dev render has counted (it does not count while a city is being built).
    dev_frames: u32,
    /// Log file shown in the log panel (`None` if logging to stderr only).
    log_path: Option<std::path::PathBuf>,
    /// Lets the screen-reader adapter and the desktop theme watcher wake the event loop.
    proxy: EventLoopProxy<AppEvent>,
    /// Light / dark as the desktop says it (`None` until known, or if it does not say).
    desktop_theme: Option<space3d_platform::SystemTheme>,
    frames: u64,
    /// First fatal error, reported by `main` after the event loop ends.
    pub error: Option<anyhow::Error>,
}

impl App {
    /// Creates the application; the window is created later, on `resumed`.
    pub fn new(log_path: Option<std::path::PathBuf>, proxy: EventLoopProxy<AppEvent>) -> Self {
        let ctx = egui::Context::default();
        space3d_ui::apply_theme(&ctx);
        crate::system_theme::watch(proxy.clone());
        Self {
            ctx,
            running: None,
            exit_after_frames: std::env::var("SPACE3D_EXIT_AFTER_FRAMES")
                .ok()
                .and_then(|v| v.parse().ok()),
            screenshot: Screenshot::from_env(),
            autosave: Autosave::new(),
            dev_export: image_export::DevExport::from_env(),
            dev_render: std::env::var_os("SPACE3D_DEV_RENDER").is_some(),
            dev_easy: crate::dev_easy::DevEasy::from_env(),
            dev_composite: composite::DevHook::from_env(),
            dev_view: dev_view(std::env::var("SPACE3D_DEV_RENDER").ok().as_deref()),
            dev_frames: 0,
            log_path,
            proxy,
            desktop_theme: None,
            frames: 0,
            error: None,
        }
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, err: anyhow::Error) {
        tracing::error!("fatal: {err:#}");
        self.error = Some(err);
        event_loop.exit();
    }

    fn redraw(&mut self, event_loop: &ActiveEventLoop) {
        let Some(run) = self.running.as_mut() else {
            return;
        };
        let mut input = run.egui_state.take_egui_input(&run.window);
        crate::system_theme::apply(&mut input, self.desktop_theme);
        run.painter.handle_screenshots(&mut input.events);
        if let Some(shot) = &self.screenshot
            && shot.save_if_received(&input.events)
        {
            event_loop.exit();
            return;
        }
        let shell = &mut run.shell;
        let output = self.ctx.run_ui(input, |ui| shell.show(ui));
        if project_file::handle_requests(shell, &run.window) {
            self.ctx.request_repaint(); // the dialogs / scene changed after the frame was drawn
        }
        let autosave_due = self.autosave.tick(shell);
        let quit = shell.take_quit();
        if quit {
            self.autosave.discard(); // the user chose to throw this work away
            discard(output);
            event_loop.exit();
            return;
        }
        let title = shell.title();
        if title != run.title {
            run.window.set_title(&title);
            run.title = title;
        }
        if image_export::wire(shell, &mut run.viewport, &mut self.dev_export, self.frames) {
            discard(output);
            event_loop.exit(); // the dev export (`SPACE3D_EXPORT_IMAGE`) is over
            return;
        }
        self.dev_easy.pick(shell, self.frames);
        self.dev_easy.save_template(shell, self.frames);
        // The dev render waits for the cities and fields to be built, so that the viewport has
        // framed them before the Render workspace takes over.
        if self.dev_render && self.frames >= 3 && !run.viewport.city_busy() {
            self.dev_frames += 1;
            match self.dev_frames {
                // The 3D view must be on screen for a while: that is where cities are built
                // and framed.
                1 => shell.set_active(Workspace::Scene),
                6 => shell.set_active(Workspace::Render),
                9 => {
                    match std::env::var("SPACE3D_DEV_RENDER_DEVICE").as_deref() {
                        Ok("cpu") => shell.set_render_device(space3d_ui::RenderDevice::Cpu),
                        Ok("gpu") => shell.set_render_device(space3d_ui::RenderDevice::Gpu),
                        _ => {}
                    }
                    shell.set_render_view(self.dev_view);
                    if !self.dev_easy.render(shell) {
                        shell.request_render();
                    }
                }
                _ => {}
            }
        }
        if self.dev_render {
            self.dev_composite
                .step(shell, &run.path, self.dev_frames, self.frames);
        }
        if path_render::wire(shell, &mut run.path, &run.viewport.view(), &self.ctx) {
            // The render goes on in its own thread, or its picture just changed: look again soon.
            self.ctx.request_repaint_after(Duration::from_millis(33));
        }
        if run.composite.wire(shell, &run.path, &self.ctx) {
            self.ctx.request_repaint(); // the texture changed after this frame was laid out
        }
        // Render the 3D view before egui paints, so this frame already shows the fresh image.
        if let Some(frame) = shell.take_viewport_frame() {
            let first_render = !run.viewport.has_texture();
            let objects = shell.scene_objects();
            let cities = shell.scene_cities();
            let fields = shell.scene_fields();
            let materials = shell.materials();
            let images = shell.images();
            let world = shell.world();
            let lights = shell.scene_lights();
            let volumes = shell.scene_volumes();
            let lens = shell.lens();
            let fog = shell.fog();
            let shadows = shell.shadows();
            let ao = shell.ao();
            let post = shell.post();
            shell.set_viewport_texture(run.viewport.update(
                &frame,
                &objects,
                &cities,
                &fields,
                (&materials, &images),
                (&world, &lights, &volumes, &lens, &fog, &shadows, &ao, &post),
            ));
            if shell.wants_perf() {
                shell.set_perf(run.viewport.perf());
            }
            if run.viewport.exporting() {
                self.ctx.request_repaint(); // the next samples of the image export
            }
            if run.viewport.city_busy() {
                self.ctx.request_repaint(); // a city is being built: look again when it lands
            }
            // The panel learns the texture id and the camera (picking, gizmos) after this frame.
            if shell.set_viewport_view(run.viewport.view()) || first_render {
                self.ctx.request_repaint();
            }
        }
        run.persist_settings(); // a language / autosave change takes effect immediately
        let mut platform_output = output.platform_output;
        if let Some(tree) = platform_output.accesskit_update.as_mut() {
            space3d_ui::name_controls(tree, &run.title); // winit cannot read a title back on X11 / Wayland
        }
        run.egui_state
            .handle_platform_output(&run.window, platform_output);

        let primitives = self.ctx.tessellate(output.shapes, output.pixels_per_point);
        let mut textures_delta = output.textures_delta;
        run.painter.paint_and_update_textures(
            ViewportId::ROOT,
            output.pixels_per_point,
            [0.0, 0.0, 0.0, 1.0],
            &primitives,
            &mut textures_delta,
            self.screenshot.as_mut().map_or_else(Vec::new, |s| {
                // A dev render is photographed when it is over, not before.
                let composite_pending = self
                    .dev_composite
                    .pending(self.frames, run.composite.busy())
                    || run.composite.busy();
                // (`dev_frames` stays at 0 while a city is built: the render has not started yet.)
                if self.dev_render
                    && (self.frames < 8
                        || self.dev_frames < 10
                        || run.path.status().running
                        || run.path.passes_busy()
                        || composite_pending)
                {
                    Vec::new()
                } else {
                    s.capture_request(self.frames)
                }
            }),
            &run.window,
        );

        // Save layouts once a drag / click finishes (cheap: skipped when unchanged).
        if self.ctx.input(|i| i.pointer.any_released()) {
            run.persist_layouts();
        }

        self.frames += 1;
        if self.screenshot.is_some() {
            self.ctx.request_repaint(); // keep rendering until the capture arrives
        }
        if self.exit_after_frames.is_some_and(|n| self.frames >= n) {
            event_loop.exit();
            return;
        }

        let delay = output
            .viewport_output
            .get(&ViewportId::ROOT)
            .map_or(std::time::Duration::MAX, |v| v.repaint_delay)
            .min(autosave_due.unwrap_or(std::time::Duration::MAX));
        if delay.is_zero() {
            run.window.request_redraw();
        } else if let Some(at) = Instant::now().checked_add(delay) {
            event_loop.set_control_flow(ControlFlow::WaitUntil(at));
        } else {
            event_loop.set_control_flow(ControlFlow::Wait);
        }
    }
}

/// Drops a frame that is never painted (the application is leaving): egui panics if the texture
/// uploads it carries (a thumbnail loaded this very frame) are dropped without being cleared.
fn discard(output: egui::FullOutput) {
    let mut textures = output.textures_delta;
    textures.clear();
}
