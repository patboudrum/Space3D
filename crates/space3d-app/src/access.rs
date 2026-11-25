//! Screen-reader support: the AccessKit adapter of the window and its events.
//!
//! egui builds the accessibility tree; AccessKit (through `egui-winit`) hands it to the
//! platform (AT-SPI on Linux, UI Automation on Windows). The tree is only built once an
//! assistive tool asks for it, so there is no cost otherwise.

use egui_winit::accesskit_winit::{Event, WindowEvent};

/// Events the application receives from outside the window system.
#[derive(Debug)]
pub enum AppEvent {
    /// A screen reader connected, asked for something, or left.
    Access(Event),
    /// The desktop's light / dark choice, read at start and when it changes (`None`: the
    /// desktop does not say).
    DesktopTheme(Option<space3d_platform::SystemTheme>),
}

impl From<Event> for AppEvent {
    fn from(event: Event) -> Self {
        AppEvent::Access(event)
    }
}

/// Applies an accessibility event to egui.
pub fn handle(state: &mut egui_winit::State, ctx: &egui::Context, event: Event) {
    match event.window_event {
        WindowEvent::InitialTreeRequested => {
            tracing::info!("a screen reader asked for the accessibility tree");
            ctx.enable_accesskit();
        }
        WindowEvent::ActionRequested(request) => state.on_accesskit_action_request(request),
        WindowEvent::AccessibilityDeactivated => {
            tracing::info!("the screen reader left");
            ctx.disable_accesskit();
        }
    }
}
