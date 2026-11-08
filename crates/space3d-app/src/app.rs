//! Application handler: window lifecycle, event routing and the egui frame loop.

use std::{num::NonZeroU32, sync::Arc, time::Instant};

use egui::ViewportId;
use egui_wgpu::winit::Painter;
use space3d_ui::GpuSummary;
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow},
    window::{Window, WindowId},
};

use crate::gpu;

/// Everything that exists once the window is created.
struct Running {
    window: Arc<Window>,
    painter: Painter,
    egui_state: egui_winit::State,
    gpu: GpuSummary,
}

/// The Space3D application; owns the egui context and, once resumed, the window and GPU state.
pub struct App {
    ctx: egui::Context,
    running: Option<Running>,
    /// Stop after this many frames (smoke tests): `SPACE3D_EXIT_AFTER_FRAMES`.
    exit_after_frames: Option<u64>,
    frames: u64,
    /// First fatal error, reported by `main` after the event loop ends.
    pub error: Option<anyhow::Error>,
}

impl App {
    /// Creates the application; the window is created later, on `resumed`.
    pub fn new() -> Self {
        let ctx = egui::Context::default();
        space3d_ui::apply_theme(&ctx);
        Self {
            ctx,
            running: None,
            exit_after_frames: std::env::var("SPACE3D_EXIT_AFTER_FRAMES")
                .ok()
                .and_then(|v| v.parse().ok()),
            frames: 0,
            error: None,
        }
    }

    fn init(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<Running> {
        let attrs = Window::default_attributes()
            .with_title("Space3D")
            .with_inner_size(LogicalSize::new(1440.0, 900.0))
            .with_min_inner_size(LogicalSize::new(640.0, 400.0));
        let window = Arc::new(event_loop.create_window(attrs)?);
        let (painter, gpu) = gpu::create_painter(event_loop, &self.ctx, &window)?;
        let egui_state = egui_winit::State::new(
            self.ctx.clone(),
            ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            painter.max_texture_side(),
        );
        Ok(Running {
            window,
            painter,
            egui_state,
            gpu,
        })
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
        let input = run.egui_state.take_egui_input(&run.window);
        let gpu = &run.gpu;
        let output = self.ctx.run_ui(input, |ui| space3d_ui::show_shell(ui, gpu));
        run.egui_state
            .handle_platform_output(&run.window, output.platform_output);

        let primitives = self.ctx.tessellate(output.shapes, output.pixels_per_point);
        let mut textures_delta = output.textures_delta;
        run.painter.paint_and_update_textures(
            ViewportId::ROOT,
            output.pixels_per_point,
            [0.0, 0.0, 0.0, 1.0],
            &primitives,
            &mut textures_delta,
            Vec::new(),
            &run.window,
        );

        self.frames += 1;
        if self.exit_after_frames.is_some_and(|n| self.frames >= n) {
            event_loop.exit();
            return;
        }

        let delay = output
            .viewport_output
            .get(&ViewportId::ROOT)
            .map_or(std::time::Duration::MAX, |v| v.repaint_delay);
        if delay.is_zero() {
            run.window.request_redraw();
        } else if let Some(at) = Instant::now().checked_add(delay) {
            event_loop.set_control_flow(ControlFlow::WaitUntil(at));
        } else {
            event_loop.set_control_flow(ControlFlow::Wait);
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.running.is_some() {
            return;
        }
        match self.init(event_loop) {
            Ok(running) => {
                running.window.request_redraw();
                self.running = Some(running);
            }
            Err(err) => self.fail(event_loop, err),
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(run) = self.running.as_mut() else {
            return;
        };
        let response = run.egui_state.on_window_event(&run.window, &event);
        if response.repaint {
            run.window.request_redraw();
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let (Some(w), Some(h)) =
                    (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
                {
                    run.painter.on_window_resized(ViewportId::ROOT, w, h);
                }
            }
            WindowEvent::RedrawRequested => self.redraw(event_loop),
            _ => {}
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        // Tear down egui-winit (Wayland clipboard thread) and the GPU surface while the
        // display connection is still alive; dropping them after the event loop segfaults.
        self.running = None;
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: winit::event::StartCause) {
        // A scheduled egui repaint came due.
        if let winit::event::StartCause::ResumeTimeReached { .. } = cause
            && let Some(run) = &self.running
        {
            run.window.request_redraw();
        }
        let _ = event_loop;
    }
}
