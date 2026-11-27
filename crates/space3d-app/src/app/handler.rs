//! The winit event handler: lifecycle events, window events and the frame pacing.

use std::num::NonZeroU32;

use egui::ViewportId;

use winit::{
    application::ApplicationHandler, event::WindowEvent, event_loop::ActiveEventLoop,
    window::WindowId,
};

use super::App;
use crate::access::{self, AppEvent};

impl ApplicationHandler<AppEvent> for App {
    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: AppEvent) {
        // The theme may be read before the window exists: keep it for the first frame.
        if let AppEvent::DesktopTheme(theme) = &event {
            self.desktop_theme = *theme;
        }
        let Some(run) = self.running.as_mut() else {
            return;
        };
        match event {
            AppEvent::Access(event) => access::handle(&mut run.egui_state, &self.ctx, event),
            AppEvent::DesktopTheme(_) => {}
        }
        run.window.request_redraw();
    }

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
            WindowEvent::CloseRequested => {
                if run.shell.request_quit() {
                    event_loop.exit();
                } else {
                    run.window.request_redraw(); // show the unsaved-changes question
                }
            }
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
        if let Some(run) = self.running.as_mut() {
            run.persist_layouts();
            run.persist_settings();
        }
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
